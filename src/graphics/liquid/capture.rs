//! One desktop duplication per active output. Only the rectangles under glass
//! windows cross from the GPU to CPU memory.
use windows::{
    Win32::{
        Foundation::{E_FAIL, HMODULE, RECT},
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_UNKNOWN,
            Direct3D11::*,
            Dxgi::{Common::*, *},
            Gdi::HMONITOR,
        },
    },
    core::{Interface, Result},
};

pub(super) struct Output {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    duplication: IDXGIOutputDuplication,
    bounds: RECT,
}

impl Output {
    pub(super) fn open(monitor: HMONITOR) -> Result<Self> {
        // SAFETY: all DXGI and immediate-context operations stay on the capture thread.
        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
            for i in 0.. {
                let adapter = factory.EnumAdapters1(i)?;
                for j in 0.. {
                    let Ok(output) = adapter.EnumOutputs(j) else {
                        break;
                    };
                    let desc = output.GetDesc()?;
                    if desc.Monitor != monitor {
                        continue;
                    }
                    if desc.Rotation != DXGI_MODE_ROTATION_IDENTITY {
                        return Err(E_FAIL.into());
                    }
                    let mut device = None;
                    D3D11CreateDevice(
                        &adapter,
                        D3D_DRIVER_TYPE_UNKNOWN,
                        HMODULE::default(),
                        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                        None,
                        D3D11_SDK_VERSION,
                        Some(&mut device),
                        None,
                        None,
                    )?;
                    let device = device.ok_or(E_FAIL)?;
                    return Ok(Self {
                        duplication: output.cast::<IDXGIOutput1>()?.DuplicateOutput(&device)?,
                        context: device.GetImmediateContext()?,
                        device,
                        bounds: desc.DesktopCoordinates,
                    });
                }
            }
        }
        Err(E_FAIL.into())
    }

    pub(super) fn acquire(&self, timeout: u32) -> Result<Option<Frame<'_>>> {
        let mut resource = None;
        let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
        // SAFETY: one outstanding frame at a time. Frame releases it on all return paths.
        unsafe {
            if let Err(error) = self
                .duplication
                .AcquireNextFrame(timeout, &mut info, &mut resource)
            {
                return if error.code() == DXGI_ERROR_WAIT_TIMEOUT {
                    Ok(None)
                } else {
                    Err(error)
                };
            }
        }
        let mut frame = Frame {
            output: self,
            texture: None,
        };
        frame.texture = Some(resource.ok_or(E_FAIL)?.cast()?);
        Ok(Some(frame))
    }
}

pub(super) struct Frame<'a> {
    output: &'a Output,
    texture: Option<ID3D11Texture2D>,
}
impl Drop for Frame<'_> {
    fn drop(&mut self) {
        // SAFETY: every Frame represents exactly one successful acquire.
        unsafe {
            let _ = self.output.duplication.ReleaseFrame();
        }
    }
}

#[derive(Default)]
pub(super) struct Readback(Option<(u32, u32, ID3D11Texture2D)>);

impl Frame<'_> {
    pub(super) fn pixels(&self, rect: RECT, cache: &mut Readback) -> Result<Vec<u8>> {
        let b = self.output.bounds;
        if rect.left < b.left
            || rect.top < b.top
            || rect.right > b.right
            || rect.bottom > b.bottom
            || rect.left >= rect.right
            || rect.top >= rect.bottom
        {
            return Err(E_FAIL.into());
        }
        let (width, height) = (
            (rect.right - rect.left) as u32,
            (rect.bottom - rect.top) as u32,
        );
        let context = &self.output.context;
        let region = D3D11_BOX {
            left: (rect.left - b.left) as u32,
            top: (rect.top - b.top) as u32,
            front: 0,
            right: (rect.right - b.left) as u32,
            bottom: (rect.bottom - b.top) as u32,
            back: 1,
        };
        let source = self.texture.as_ref().ok_or(E_FAIL)?;
        // SAFETY: the crop is inside the acquired BGRA output. The staging resource
        // belongs to this device. Its mapped rows are copied before Unmap.
        unsafe {
            if cache
                .0
                .as_ref()
                .is_none_or(|(w, h, _)| (*w, *h) != (width, height))
            {
                let mut texture = None;
                self.output.device.CreateTexture2D(
                    &D3D11_TEXTURE2D_DESC {
                        Width: width,
                        Height: height,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        SampleDesc: DXGI_SAMPLE_DESC {
                            Count: 1,
                            Quality: 0,
                        },
                        Usage: D3D11_USAGE_STAGING,
                        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                        ..Default::default()
                    },
                    None,
                    Some(&mut texture),
                )?;
                cache.0 = Some((width, height, texture.ok_or(E_FAIL)?));
            }
            let target = &cache.0.as_ref().ok_or(E_FAIL)?.2;
            context.CopySubresourceRegion(target, 0, 0, 0, 0, source, 0, Some(&region));
            let mut pixels = Vec::with_capacity((width * height * 4) as usize);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(target, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            for y in 0..height {
                let row = map.pData.cast::<u8>().add((y * map.RowPitch) as usize);
                pixels.extend_from_slice(std::slice::from_raw_parts(row, width as usize * 4));
            }
            context.Unmap(target, 0);
            Ok(pixels)
        }
    }
}
