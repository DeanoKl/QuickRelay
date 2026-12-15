//! Window-targeted pixel capture via `Windows.Graphics.Capture` (WGC).
//!
//! Used when the target game is unfocused (covered by another window on the same monitor in
//! Borderless Windowed mode) so the scoreboard reader can still inspect the game's compositor
//! surface without touching game memory, files, or injecting DLLs.

#[cfg(windows)]
mod win_impl {
    use std::sync::mpsc;
    use std::time::Duration;
    use windows::core::Interface;
    use windows::Foundation::TypedEventHandler;
    use windows::Graphics::Capture::{
        Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession,
    };
    use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
    use windows::Graphics::DirectX::DirectXPixelFormat;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
    use windows::Win32::Graphics::Direct3D11::{
        D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
        D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ,
        D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
    };
    use windows::Win32::Graphics::Dxgi::IDXGIDevice;
    use windows::Win32::System::WinRT::Direct3D11::{
        CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
    };
    use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
    use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

    pub struct WgcSession {
        hwnd: isize,
        d3d_device: ID3D11Device,
        d3d_context: ID3D11DeviceContext,
        frame_pool: Direct3D11CaptureFramePool,
        session: GraphicsCaptureSession,
        notify_rx: mpsc::Receiver<()>,
    }

    impl WgcSession {
        pub fn new(hwnd: isize) -> Option<Self> {
            unsafe {
                let _ = RoInitialize(RO_INIT_MULTITHREADED);

                let mut d3d_device: Option<ID3D11Device> = None;
                let mut d3d_context: Option<ID3D11DeviceContext> = None;
                D3D11CreateDevice(
                    None,
                    D3D_DRIVER_TYPE_HARDWARE,
                    None,
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut d3d_device),
                    None,
                    Some(&mut d3d_context),
                )
                .ok()?;
                let d3d_device = d3d_device?;
                let d3d_context = d3d_context?;

                let dxgi_device: IDXGIDevice = d3d_device.cast().ok()?;
                let inspectable = CreateDirect3D11DeviceFromDXGIDevice(&dxgi_device).ok()?;
                let winrt_device: IDirect3DDevice = inspectable.cast().ok()?;

                let interop =
                    windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()
                        .ok()?;
                let item: GraphicsCaptureItem =
                    interop.CreateForWindow(HWND(hwnd as *mut _)).ok()?;
                let size = item.Size().ok()?;
                if size.Width <= 0 || size.Height <= 0 {
                    return None;
                }

                let frame_pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
                    &winrt_device,
                    DirectXPixelFormat::B8G8R8A8UIntNormalized,
                    1,
                    size,
                )
                .ok()?;

                let (tx, notify_rx) = mpsc::sync_channel::<()>(1);
                let _ = frame_pool.FrameArrived(&TypedEventHandler::<
                    Direct3D11CaptureFramePool,
                    windows::core::IInspectable,
                >::new(move |_, _| {
                    let _ = tx.try_send(());
                    Ok(())
                }));

                let session = frame_pool.CreateCaptureSession(&item).ok()?;
                // Hide the yellow capture border on Windows 11 22H2+ (ignored on older builds).
                let _ = session.SetIsBorderRequired(false);
                let _ = session.SetIsCursorCaptureEnabled(false);
                session.StartCapture().ok()?;

                Some(Self {
                    hwnd,
                    d3d_device,
                    d3d_context,
                    frame_pool,
                    session,
                    notify_rx,
                })
            }
        }

        pub fn hwnd(&self) -> isize {
            self.hwnd
        }

        /// Captures a window-relative crop `(rel_x, rel_y, w, h)` as `(luma, bgra, width, height)`.
        pub fn capture_frame(
            &mut self,
            rel_x: i32,
            rel_y: i32,
            w: i32,
            h: i32,
        ) -> Option<(Vec<u8>, Vec<u8>, usize, usize)> {
            if w <= 0 || h <= 0 || w > 4096 || h > 2048 {
                return None;
            }
            // Drain any queued notification, then wait briefly if no frame is ready yet.
            let frame = match self.frame_pool.TryGetNextFrame() {
                Ok(f) => f,
                Err(_) => {
                    let _ = self.notify_rx.recv_timeout(Duration::from_millis(120));
                    self.frame_pool.TryGetNextFrame().ok()?
                }
            };
            // Keep only the newest frame if multiple arrived.
            let mut latest = frame;
            while let Ok(newer) = self.frame_pool.TryGetNextFrame() {
                latest = newer;
            }

            let surface = latest.Surface().ok()?;
            let access: IDirect3DDxgiInterfaceAccess = surface.cast().ok()?;
            let src_tex: ID3D11Texture2D = unsafe { access.GetInterface().ok()? };

            let mut desc = D3D11_TEXTURE2D_DESC::default();
            unsafe { src_tex.GetDesc(&mut desc) };

            let x0 = rel_x.max(0) as u32;
            let y0 = rel_y.max(0) as u32;
            if x0 >= desc.Width || y0 >= desc.Height {
                return None;
            }
            let cw = (w as u32).min(desc.Width - x0);
            let ch = (h as u32).min(desc.Height - y0);
            if cw == 0 || ch == 0 {
                return None;
            }

            let staging_desc = D3D11_TEXTURE2D_DESC {
                Width: desc.Width,
                Height: desc.Height,
                MipLevels: 1,
                ArraySize: 1,
                Format: desc.Format,
                SampleDesc: desc.SampleDesc,
                Usage: D3D11_USAGE_STAGING,
                BindFlags: 0,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                MiscFlags: 0,
            };
            let mut staging: Option<ID3D11Texture2D> = None;
            unsafe {
                self.d3d_device
                    .CreateTexture2D(&staging_desc, None, Some(&mut staging))
                    .ok()?;
            }
            let staging = staging?;
            unsafe {
                self.d3d_context.CopyResource(&staging, &src_tex);
            }

            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            unsafe {
                self.d3d_context
                    .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                    .ok()?;
            }

            let row_pitch = mapped.RowPitch as usize;
            let base = mapped.pData as *const u8;
            let cap = (cw * ch) as usize;
            let mut luma = Vec::with_capacity(cap);
            let mut bgra = Vec::with_capacity(cap * 4);
            unsafe {
                for row in y0..(y0 + ch) {
                    let row_ptr = base.add(row as usize * row_pitch);
                    for col in x0..(x0 + cw) {
                        let px = row_ptr.add(col as usize * 4);
                        let b = *px;
                        let g = *px.add(1);
                        let r = *px.add(2);
                        let a = *px.add(3);
                        bgra.extend_from_slice(&[b, g, r, a]);
                        luma.push(((r as u32 * 299 + g as u32 * 587 + b as u32 * 114) / 1000) as u8);
                    }
                }
                self.d3d_context.Unmap(&staging, 0);
            }

            Some((luma, bgra, cw as usize, ch as usize))
        }
    }

    impl Drop for WgcSession {
        fn drop(&mut self) {
            let _ = self.session.Close();
            let _ = self.frame_pool.Close();
        }
    }
}

#[cfg(windows)]
pub use win_impl::WgcSession;
