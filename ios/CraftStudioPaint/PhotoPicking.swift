import Photos
import PhotosUI
import UIKit
import UniformTypeIdentifiers

/// Where a photo comes from.
enum PhotoSource {
    case library, camera
}

/// What came of asking for one.
enum PhotoAnswer {
    /// A photo as a file the core reads.
    case photo(name: String, data: Data)
    case none
    case failed(String)
}

/// The system's photo library or camera shown for one picture: what came of it, told once on the
/// interface's thread. The library's picker needs no leave: only the photo picked comes to the app.
@MainActor
final class PhotoPicking: NSObject, PHPickerViewControllerDelegate, UIImagePickerControllerDelegate,
    UINavigationControllerDelegate, UIAdaptivePresentationControllerDelegate {
    private var done: ((PhotoPicking, PhotoAnswer) -> Void)?

    init(_ done: @escaping (PhotoPicking, PhotoAnswer) -> Void) {
        self.done = done
    }

    func show(_ source: PhotoSource, over controller: UIViewController) {
        let picker: UIViewController
        switch source {
        case .library:
            var wanted = PHPickerConfiguration()
            wanted.filter = .images
            wanted.selectionLimit = 1
            // a photo kept as HEIC comes as a JPEG
            wanted.preferredAssetRepresentationMode = .compatible
            let library = PHPickerViewController(configuration: wanted)
            library.delegate = self
            picker = library
        case .camera:
            guard UIImagePickerController.isSourceTypeAvailable(.camera) else { return finish(.none) }
            let camera = UIImagePickerController()
            camera.sourceType = .camera
            camera.modalPresentationStyle = .fullScreen
            camera.delegate = self
            picker = camera
        }
        controller.present(picker, animated: true)
        // (one swiped away picked nothing)
        picker.presentationController?.delegate = self
    }

    private func finish(_ answer: PhotoAnswer) {
        let done = self.done
        self.done = nil
        done?(self, answer)
    }

    /// The kinds of picture the core reads, as the system names them.
    private nonisolated static let read = [UTType.png, .jpeg, .webP, .tiff, .bmp].map(\.identifier)

    /// `data`, a picture of a kind the core doesn't read, as one it does (turned the way it is seen).
    private nonisolated static func plain(_ data: Data) -> Data? {
        guard let image = UIImage(data: data) else { return nil }
        return image.imageOrientation == .up ? image.pngData() : image.jpegData(compressionQuality: 0.95)
    }

    // MARK: PHPickerViewControllerDelegate

    func picker(_ picker: PHPickerViewController, didFinishPicking results: [PHPickerResult]) {
        picker.dismiss(animated: true)
        guard let item = results.first?.itemProvider else { return finish(.none) }
        let known = item.registeredTypeIdentifiers.first(where: Self.read.contains)
        let name = (item.suggestedName ?? "Photo") + ".jpg"
        _ = item.loadDataRepresentation(forTypeIdentifier: known ?? UTType.image.identifier) { [weak self] data, error in
            let photo = known == nil ? data.flatMap(Self.plain) : data
            let why = error.map(plainWords) ?? "it isn't a picture"
            DispatchQueue.main.async { [weak self] in
                self?.finish(photo.map { .photo(name: name, data: $0) } ?? .failed(why))
            }
        }
    }

    // MARK: UIImagePickerControllerDelegate

    func imagePickerController(
        _ picker: UIImagePickerController, didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]
    ) {
        picker.dismiss(animated: true)
        guard let image = info[.originalImage] as? UIImage else { return finish(.failed("no picture came")) }
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            // (a JPEG says which way up it is, and the core turns it)
            let data = image.jpegData(compressionQuality: 0.95)
            DispatchQueue.main.async { [weak self] in
                self?.finish(data.map { .photo(name: "Photo.jpg", data: $0) } ?? .failed("it couldn't be written"))
            }
        }
    }

    func imagePickerControllerDidCancel(_ picker: UIImagePickerController) {
        picker.dismiss(animated: true)
        finish(.none)
    }

    func presentationControllerDidDismiss(_ presentationController: UIPresentationController) {
        finish(.none)
    }
}

/// Adds `picture` to the person's photo library as `name`, the system asking them first whether the app
/// may: `done` with what to say of it, on any thread.
func addToPhotos(_ picture: Data, name: String, _ done: @escaping (String) -> Void) {
    PHPhotoLibrary.requestAuthorization(for: .addOnly) { leave in
        guard leave == .authorized || leave == .limited else {
            done("The app may not add to your photo library: Settings › Privacy & Security › Photos turns it on.")
            return
        }
        PHPhotoLibrary.shared().performChanges({
            let options = PHAssetResourceCreationOptions()
            options.originalFilename = name
            PHAssetCreationRequest.forAsset().addResource(with: .photo, data: picture, options: options)
        }, completionHandler: { added, error in
            if let error { logProblem(what: "adding to the photo library", text: plainWords(error)) }
            done(added ? "The drawing is in your photo library." : "The drawing couldn't be added to your photo library.")
        })
    }
}
