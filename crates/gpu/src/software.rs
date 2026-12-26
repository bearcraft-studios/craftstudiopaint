//! Software GPUs: the processor drawing in a graphics chip's place, many times slower.

use crate::wgpu;

/// What to do with a backend that offers only a software GPU ([`is_software`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Software {
    /// Another backend may draw on the computer's own chip: no device is made.
    Refused,
    /// It is what there is.
    Taken,
}

/// Why a backend gave no device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotMade {
    /// It offers only the software GPU of this name, which was refused.
    OnlySoftware(String),
    Failed(String),
}

impl From<String> for NotMade {
    fn from(why: String) -> NotMade {
        NotMade::Failed(why)
    }
}

impl From<NotMade> for String {
    fn from(why: NotMade) -> String {
        match why {
            NotMade::OnlySoftware(gpu) => format!("only a software GPU: {gpu}"),
            NotMade::Failed(why) => why,
        }
    }
}

/// Whether `gpu` is a software one: Windows' own ("Microsoft Basic Render Driver"), Mesa's or
/// SwiftShader. By its type where the backend gives one, and by its name, as OpenGL gives no type:
/// OpenGL laid over Windows' software GPU ("D3D12 (Microsoft Basic Render Driver)") would pass for
/// a chip.
pub fn is_software(gpu: &wgpu::AdapterInfo) -> bool {
    const NAMES: [&str; 7] =
        ["basic render", "gdi generic", "llvmpipe", "lavapipe", "softpipe", "swiftshader", "software rasterizer"];
    let name = gpu.name.to_ascii_lowercase();
    gpu.device_type == wgpu::DeviceType::Cpu || NAMES.iter().any(|n| name.contains(n))
}

impl Software {
    /// Fails where `gpu` is a software one that is refused.
    pub(crate) fn allows(self, gpu: &wgpu::AdapterInfo) -> Result<(), NotMade> {
        if self == Software::Refused && is_software(gpu) {
            return Err(NotMade::OnlySoftware(gpu.name.clone()));
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use wgpu::{Backend, DeviceType};

    fn gpu(kind: DeviceType, backend: Backend, name: &str) -> wgpu::AdapterInfo {
        wgpu::AdapterInfo { name: name.to_owned(), ..wgpu::AdapterInfo::new(kind, backend) }
    }

    #[test]
    fn a_software_gpu_is_refused_by_its_type_or_its_name_and_a_chip_never() {
        for software in [
            gpu(DeviceType::Cpu, Backend::Dx12, "Microsoft Basic Render Driver"),
            gpu(DeviceType::Cpu, Backend::Vulkan, "llvmpipe (LLVM 19.1.7, 256 bits)"),
            gpu(DeviceType::Cpu, Backend::Vulkan, "a name not known"),
            // OpenGL tells no type
            gpu(DeviceType::Other, Backend::Gl, "D3D12 (Microsoft Basic Render Driver)"),
            gpu(DeviceType::Other, Backend::Gl, "zink Vulkan 1.4(llvmpipe (LLVM 19.1.7, 256 bits))"),
            gpu(DeviceType::Other, Backend::Gl, "softpipe"),
            gpu(DeviceType::Other, Backend::Gl, "GDI Generic"),
        ] {
            let name = software.name.clone();
            assert_eq!(Software::Refused.allows(&software), Err(NotMade::OnlySoftware(name)));
            assert_eq!(Software::Taken.allows(&software), Ok(()));
        }
        for chip in [
            gpu(DeviceType::DiscreteGpu, Backend::Vulkan, "NVIDIA GeForce RTX 4090"),
            gpu(DeviceType::IntegratedGpu, Backend::Gl, "Intel(R) HD Graphics 4600"),
            gpu(DeviceType::Other, Backend::Gl, "Mesa Intel(R) HD Graphics 4600 (HSW GT2)"),
            gpu(DeviceType::Other, Backend::Gl, "D3D12 (AMD Radeon RX 580)"),
            gpu(DeviceType::VirtualGpu, Backend::Vulkan, "Virtio-GPU Venus (Intel UHD 630)"),
        ] {
            assert_eq!(Software::Refused.allows(&chip), Ok(()), "{}", chip.name);
        }
    }

    /// The name and type Windows' own software GPU really gives.
    #[test]
    #[cfg(windows)]
    fn windows_own_software_gpu_is_known_for_one() {
        let mut about = wgpu::InstanceDescriptor::new_without_display_handle();
        about.backends = wgpu::Backends::DX12;
        let asked = wgpu::RequestAdapterOptions { force_fallback_adapter: true, ..Default::default() };
        let Ok(adapter) = pollster::block_on(wgpu::Instance::new(about).request_adapter(&asked)) else { return };
        let info = adapter.get_info();
        println!("{} ({:?})", info.name, info.device_type);
        assert!(is_software(&info), "{info:?}");
    }
}
