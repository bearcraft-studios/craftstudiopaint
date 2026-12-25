//! Pictures brought onto the canvas and handed out of the app: File › Import (a file, a photo, one just
//! taken, each on an image material layer of its own), Create new from photo library, Export to photo
//! library and Quick Share. Which of them the system has the app says at its start.

use craftstudiopaint_engine::raster::Raster;

use super::{Ui, UiRequest};
use crate::editor::Editor;
use crate::touch::Touches;
use crate::{FileKind, Session, imports};

/// Where a picture comes from and what is made of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportFrom {
    /// Import › Image: a file's, on a layer.
    Image,
    /// Import › Pattern from Image: a file's, tiled over the whole canvas.
    Pattern,
    /// Import › From photo library.
    Photo,
    /// Import › Camera.
    Camera,
    /// Create new from photo library: a canvas of its own.
    NewFromPhoto,
}

/// What the system has for pictures (its rows in the File menu are greyed or left out without it).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, uniffi::Record)]
pub struct SystemPictures {
    /// A photo library to pick from and add to (`UiRequest::PickPhoto`, `UiRequest::SavePhoto`): the
    /// iPad's, whose File menu names it where the Android tablet's names the device's storage.
    pub photos: bool,
    /// A camera the app may take a picture with (`UiRequest::TakePhoto`).
    pub camera: bool,
    /// Other apps to hand a picture to (`UiRequest::SharePicture`).
    pub share: bool,
}

/// What the picture asked for is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PictureFor {
    /// One of Color Match's sources.
    #[default]
    Match,
    /// The export watermark's.
    Watermark,
    SubView,
    Layer,
    Pattern,
    NewCanvas,
}

impl Ui {
    /// A picture is asked for: what is picked next is for `what`, whatever an earlier picker given up
    /// was for.
    pub(crate) fn ask_picture(&mut self, what: PictureFor, how: UiRequest) {
        self.picture_for = what;
        self.requests.push(how);
    }

    /// Whether the picture that came is for `what` (and then no longer waited for).
    pub(crate) fn picture_is_for(&mut self, what: PictureFor) -> bool {
        let is = self.picture_for == what;
        if is {
            self.picture_for = PictureFor::default();
        }
        is
    }

    /// File › Import's lines and Create new from photo library.
    pub(crate) fn import_from(&mut self, from: ImportFrom) {
        let has = self.system_pictures;
        let (what, how, there) = match from {
            ImportFrom::Image => (PictureFor::Layer, UiRequest::OpenPicture, true),
            ImportFrom::Pattern => (PictureFor::Pattern, UiRequest::OpenPicture, true),
            ImportFrom::Photo => (PictureFor::Layer, UiRequest::PickPhoto, has.photos),
            ImportFrom::Camera => (PictureFor::Layer, UiRequest::TakePhoto, has.camera),
            ImportFrom::NewFromPhoto => (PictureFor::NewCanvas, UiRequest::PickPhoto, has.photos),
        };
        if there {
            self.ask_picture(what, how);
        }
    }

    /// Export to photo library: the canvas as one picture among the person's photos.
    pub(crate) fn export_photo(&mut self) {
        if self.system_pictures.photos {
            self.requests.push(UiRequest::SavePhoto { name: self.file_name(FileKind::Png) });
        }
    }

    /// Quick Share: the canvas as one picture to another app.
    pub(crate) fn share_canvas(&mut self) {
        if self.system_pictures.share {
            self.requests.push(UiRequest::SharePicture { name: self.file_name(FileKind::Png) });
        }
    }

    /// `picture`, of a file or photo named `name`, put on a layer of its own right above the chosen one,
    /// the operation tool's Object then in hand to place it (as with a material put on the canvas).
    fn import_picture(&mut self, e: &mut Editor, t: &mut Touches, name: &str, picture: Raster, tiling: bool) -> bool {
        if !e.import_picture(&imports::stem(name), picture, tiling) {
            return false;
        }
        if !self.simple {
            self.object_in_hand(e, t);
        }
        self.bump();
        true
    }
}

#[uniffi::export]
impl Session {
    /// What the system has for pictures; until it is said, nothing.
    pub fn set_system_pictures(&self, pictures: SystemPictures) {
        self.with(|st| {
            st.ui.system_pictures = pictures;
            st.ui.bump();
        });
    }
}

impl Session {
    /// The picture that came, when it is for the canvas or for a new one: put there. None when it is for
    /// something else.
    pub(crate) fn picture_came(&self, name: &str, bytes: &[u8]) -> Option<bool> {
        let canvas = [PictureFor::Layer, PictureFor::Pattern, PictureFor::NewCanvas];
        let what = self.with(|st| canvas.into_iter().find(|w| st.ui.picture_is_for(*w)))?;
        // (read before the session is taken: a photo of many megapixels takes a while)
        let (w, h, rgba) = match imports::any_picture_rgba(name, bytes) {
            Ok(p) => p,
            Err(why) => {
                self.with(|st| st.ui.tell(why));
                return Some(false);
            }
        };
        if what == PictureFor::NewCanvas {
            return Some(self.paste_pixels(w, h, rgba, true));
        }
        let picture = imports::raster_from_straight(w, h, &rgba);
        drop(rgba);
        let tiling = what == PictureFor::Pattern;
        Some(self.with(|st| st.ui.import_picture(&mut st.editor, &mut st.touches, name, picture, tiling)))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::touch::ToolMode;
    use crate::ui::layout::LayoutKind;
    use crate::ui::{Action, Dialog, build, menus};

    const IPAD: SystemPictures = SystemPictures { photos: true, camera: true, share: true };

    fn app(desktop: bool, has: SystemPictures) -> Arc<Session> {
        let s = Session::for_app(if desktop { LayoutKind::Desktop } else { LayoutKind::Tablet }, desktop);
        s.set_viewport(2266.0, 1488.0, 2.0, 0.0, 0.0, 0.0, 0.0);
        s.set_system_pictures(has);
        s.ui_frame();
        s.take_requests();
        s
    }

    fn act(s: &Session, a: Action) -> Vec<UiRequest> {
        s.with(|st| st.ui.act(&mut st.editor, &mut st.touches, a));
        s.take_requests()
    }

    /// A PNG `w` × `h` of one colour.
    fn png(w: u32, h: u32) -> Vec<u8> {
        let rgba = [200, 40, 90, 255].repeat(w as usize * h as usize);
        crate::editor::clipboard::png_of(w, h, &rgba, 72).expect("a PNG")
    }

    fn file_menu(s: &Session) -> Vec<menus::Item> {
        s.with(|st| build::menu_items(&st.ui, &st.editor, 0))
    }

    fn line(items: &[menus::Item], label: &str) -> menus::Item {
        items.iter().find(|i| i.label == label).unwrap_or_else(|| panic!("no {label}")).clone()
    }

    #[test]
    fn an_image_comes_in_on_a_layer_of_its_own_in_the_middle_in_every_app() {
        for (desktop, from, ask) in [
            (true, ImportFrom::Image, UiRequest::OpenPicture),
            (false, ImportFrom::Image, UiRequest::OpenPicture),
            (false, ImportFrom::Photo, UiRequest::PickPhoto),
            (false, ImportFrom::Camera, UiRequest::TakePhoto),
        ] {
            let s = app(desktop, IPAD);
            let (w, h) = s.with(|st| st.editor.canvas_size());
            let layers = s.with(|st| st.editor.document().layers.len());
            assert_eq!(act(&s, Action::Import(from)), [ask], "{from:?}");
            assert!(s.add_picture("Tree.png".into(), png(60, 40)), "{from:?}");
            s.with(|st| {
                let e = &st.editor;
                assert_eq!(e.document().layers.len(), layers + 1);
                let l = e.document().layer(e.layer()).expect("the layer");
                let m = l.material.as_ref().expect("an image material layer");
                assert_eq!((l.name.as_str(), m.tiling, m.scale_x, m.scale_y), ("Tree", false, 100.0, 100.0));
                assert_eq!((m.picture.width(), m.picture.height()), (60, 40));
                assert_eq!((m.centre.x, m.centre.y), (w as f32 / 2.0, h as f32 / 2.0));
                // the object tool in hand, to place it
                assert_eq!(st.touches.mode, ToolMode::Operation(0));
                // one step
                assert!(st.editor.undo() && st.editor.document().layers.len() == layers);
            });
        }
    }

    #[test]
    fn a_photo_larger_than_the_canvas_is_shrunk_to_fit_and_a_pattern_is_tiled_as_it_is() {
        let s = app(false, IPAD);
        let (w, h) = s.with(|st| st.editor.canvas_size());
        act(&s, Action::Import(ImportFrom::Photo));
        assert!(s.add_picture("IMG_0001.jpg".into(), png(w * 2, h)));
        let scale = |s: &Session| {
            s.with(|st| {
                let m = st.editor.document().layer(st.editor.layer()).and_then(|l| l.material.clone()).expect("it");
                (m.scale_x, m.scale_y, m.tiling)
            })
        };
        assert_eq!(scale(&s), (50.0, 50.0, false));
        assert_eq!(act(&s, Action::Import(ImportFrom::Pattern)), [UiRequest::OpenPicture]);
        assert!(s.add_picture("Bricks.png".into(), png(w * 2, h)));
        assert_eq!(scale(&s), (100.0, 100.0, true));
    }

    #[test]
    fn create_new_from_photo_library_makes_a_canvas_of_the_photo() {
        let s = app(false, IPAD);
        let docs = s.document_names().len();
        assert_eq!(act(&s, Action::Import(ImportFrom::NewFromPhoto)), [UiRequest::PickPhoto]);
        assert!(s.add_picture("IMG_0002.jpg".into(), png(120, 90)));
        assert_eq!(s.document_names().len(), docs + 1);
        assert_eq!(s.with(|st| st.editor.canvas_size()), (120, 90));
        assert!(s.unsaved());
    }

    #[test]
    fn a_picker_given_up_leaves_the_next_picture_to_what_asks_for_it() {
        let s = app(false, IPAD);
        let layers = |s: &Session| s.with(|st| st.editor.document().layers.len());
        let was = layers(&s);
        // nothing picked for the canvas; then one for the Sub View
        act(&s, Action::Import(ImportFrom::Image));
        act(&s, Action::SubImport);
        assert!(s.add_picture("Look.png".into(), png(8, 8)));
        assert_eq!(layers(&s), was);
        assert!(s.with(|st| st.ui.sub_view.picture().is_some()));
        // the watermark's given up, then one for the canvas
        act(&s, Action::WatermarkPicture);
        act(&s, Action::Import(ImportFrom::Image));
        assert!(s.add_picture("Tree.png".into(), png(8, 8)));
        assert_eq!(layers(&s), was + 1);
    }

    #[test]
    fn a_picture_that_cant_be_read_is_told_of_and_changes_nothing() {
        let s = app(false, IPAD);
        let was = s.with(|st| (st.editor.edits(), st.editor.document().layers.len()));
        act(&s, Action::Import(ImportFrom::Image));
        assert!(!s.add_picture("Notes.png".into(), b"no picture".to_vec()));
        assert_eq!(s.with(|st| (st.editor.edits(), st.editor.document().layers.len())), was);
        assert!(s.with(|st| matches!(st.ui.dialog, Some(Dialog::Message(_)))));
    }

    #[test]
    fn the_file_menus_picture_lines_are_lit_where_the_system_has_them() {
        let picture = |s: &Session, l: &str| {
            let sub = line(&file_menu(s), "Import").sub;
            sub.iter().find(|i| i.label == l).map(|i| i.enabled)
        };
        // the iPad: the photo library named where the Android tablet's menu names the storage
        let s = app(false, IPAD);
        let file = file_menu(&s);
        for l in ["Create new from photo library...", "Export to photo library", "Quick Share..."] {
            assert!(line(&file, l).enabled, "{l}");
        }
        for l in ["Create new from device storage...", "Flatten and save to device storage", "File operation/Share..."]
        {
            assert!(file.iter().all(|i| i.label != l), "{l}");
        }
        assert!(!file.last().expect("a line").separator);
        for l in ["Image...", "Pattern from Image...", "Camera...", "From photo library..."] {
            assert_eq!(picture(&s, l), Some(true), "{l}");
        }
        let png = format!("{}.png", s.with(|st| st.ui.name.clone()));
        let named = |r: Vec<UiRequest>| match r.as_slice() {
            [UiRequest::SavePhoto { name }] => (0, name.clone()),
            [UiRequest::SharePicture { name }] => (1, name.clone()),
            _ => panic!("{r:?}"),
        };
        assert_eq!(named(act(&s, Action::ExportPhoto)), (0, png.clone()));
        assert_eq!(named(act(&s, Action::ShareCanvas)), (1, png));
        // an iPad without a camera
        assert_eq!(picture(&app(false, SystemPictures { camera: false, ..IPAD }), "Camera..."), Some(false));
        // where the app said nothing of them: files alone, the rest greyed and asking for nothing
        for desktop in [false, true] {
            let s = app(desktop, SystemPictures::default());
            assert_eq!((picture(&s, "Image..."), picture(&s, "Pattern from Image...")), (Some(true), Some(true)));
            assert_eq!(picture(&s, "From photo library..."), None);
            assert_ne!(picture(&s, "Camera..."), Some(true));
            for a in [
                Action::Import(ImportFrom::Photo),
                Action::Import(ImportFrom::Camera),
                Action::Import(ImportFrom::NewFromPhoto),
                Action::ExportPhoto,
                Action::ShareCanvas,
            ] {
                assert_eq!(act(&s, a), [], "{a:?}");
            }
        }
    }
}
