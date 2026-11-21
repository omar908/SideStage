//! Bounded, CPU-readback WGC experiment; not a production GPU renderer.
use std::{
    sync::{mpsc, Arc, Mutex},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows::{
    core::Interface,
    Graphics::{
        Capture::*,
        DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
    },
    Win32::{
        Foundation::{HMODULE, HWND},
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_HARDWARE,
            Direct3D11::*,
            Dxgi::{Common::DXGI_FORMAT_B8G8R8A8_UNORM, IDXGIDevice},
        },
        System::WinRT::{
            Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess},
            Graphics::Capture::IGraphicsCaptureItemInterop,
            RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED,
        },
    },
};

#[derive(Default)]
pub struct Frames {
    pub pixels: Vec<u8>,
    pub width: i32,
    pub height: i32,
    pub samples: u64,
    pub changes: u64,
    pub last: Option<Instant>,
    pub changed: Option<Instant>,
    pub error: Option<String>,
}
impl Frames {
    fn update(&mut self, width: i32, height: i32, pixels: Vec<u8>) {
        let now = Instant::now();
        if self.width != width || self.height != height || self.pixels != pixels {
            self.changes += 1;
            self.changed = Some(now);
        }
        self.width = width;
        self.height = height;
        self.pixels = pixels;
        self.samples += 1;
        self.last = Some(now);
        self.error = None;
    }
    pub fn status(&self) -> String {
        if let Some(e) = &self.error {
            return format!("WGC: {e}");
        }
        match self.last {
            None => "WGC: waiting for a frame".into(),
            Some(t) => format!(
                "WGC: {} samples / {} changes\nFrame {:.1}s ago; change {:.1}s ago",
                self.samples,
                self.changes,
                t.elapsed().as_secs_f64(),
                self.changed.unwrap_or(t).elapsed().as_secs_f64()
            ),
        }
    }
}
pub struct Capture {
    pub frames: Arc<Mutex<Frames>>,
    stop: mpsc::Sender<()>,
    worker: Option<JoinHandle<()>>,
}
impl Capture {
    pub fn start(source: u64) -> Result<Self, String> {
        let frames = Arc::new(Mutex::new(Frames::default()));
        let shared = frames.clone();
        let (stop, rx) = mpsc::channel();
        let (ready, ready_rx) = mpsc::sync_channel(1);
        let worker = thread::spawn(move || unsafe {
            if let Err(e) = RoInitialize(RO_INIT_MULTITHREADED) {
                let _ = ready.send(Err(e.to_string()));
                return;
            }
            {
                match Engine::new(source) {
                    Err(e) => {
                        let _ = ready.send(Err(e.to_string()));
                    }
                    Ok(mut engine) => {
                        let _ = ready.send(Ok(()));
                        while rx.recv_timeout(Duration::from_millis(100))
                            == Err(mpsc::RecvTimeoutError::Timeout)
                        {
                            match engine.sample() {
                                Ok(Some((w, h, p))) => shared.lock().unwrap().update(w, h, p),
                                Ok(None) => {}
                                Err(e) => shared.lock().unwrap().error = Some(e.to_string()),
                            }
                        }
                    }
                }
            }
            RoUninitialize();
        });
        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                frames,
                stop,
                worker: Some(worker),
            }),
            result => {
                let _ = worker.join();
                Err(format!(
                    "WGC startup: {}",
                    match result {
                        Ok(Err(e)) => e,
                        _ => "worker stopped".into(),
                    }
                ))
            }
        }
    }
}
impl Drop for Capture {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}
struct Engine {
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    winrt: IDirect3DDevice,
    size: windows::Graphics::SizeInt32,
    staging: Option<ID3D11Texture2D>,
}
impl Engine {
    unsafe fn new(source: u64) -> windows::core::Result<Self> {
        if !GraphicsCaptureSession::IsSupported()? {
            return Err(windows::core::Error::new(
                windows::core::HRESULT(0x80004001u32 as i32),
                "Windows.Graphics.Capture is unsupported",
            ));
        }
        let interop: IGraphicsCaptureItemInterop =
            windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        let item: GraphicsCaptureItem = interop.CreateForWindow(HWND(source as usize as _))?;
        let (mut device, mut context) = (None, None);
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )?;
        let device = device.unwrap();
        let context = context.unwrap();
        let dxgi: IDXGIDevice = device.cast()?;
        let winrt: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dxgi)?.cast()?;
        let size = item.Size()?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &winrt,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            2,
            size,
        )?;
        let session = pool.CreateCaptureSession(&item)?;
        session.SetIsCursorCaptureEnabled(false)?;
        session.StartCapture()?;
        Ok(Self {
            pool,
            session,
            device,
            context,
            winrt,
            size,
            staging: None,
        })
    }
    unsafe fn sample(&mut self) -> windows::core::Result<Option<(i32, i32, Vec<u8>)>> {
        // The WinRT binding maps a successful null frame to E_POINTER (empty queue).
        let frame = match self.pool.TryGetNextFrame() {
            Ok(f) => f,
            Err(e) if e.code() == windows::core::HRESULT(0x80004003u32 as i32) => return Ok(None),
            Err(e) => return Err(e),
        };
        let result = (|| {
            let size = frame.ContentSize()?;
            if size.Width <= 0 || size.Height <= 0 {
                return Ok(None);
            }
            if size != self.size {
                return Ok(None);
            }
            let access: IDirect3DDxgiInterfaceAccess = frame.Surface()?.cast()?;
            let texture: ID3D11Texture2D = access.GetInterface()?;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            texture.GetDesc(&mut desc);
            if desc.Width < size.Width as u32 || desc.Height < size.Height as u32 {
                return Ok(None);
            }
            if self.staging.is_none() {
                desc.Usage = D3D11_USAGE_STAGING;
                desc.BindFlags = 0;
                desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
                desc.MiscFlags = 0;
                let mut staging = None;
                self.device
                    .CreateTexture2D(&desc, None, Some(&mut staging))?;
                self.staging = staging;
            }
            let staging = self.staging.as_ref().unwrap();
            let mut staged = D3D11_TEXTURE2D_DESC::default();
            staging.GetDesc(&mut staged);
            if staged.Width != desc.Width || staged.Height != desc.Height {
                self.staging = None;
                return Ok(None);
            }
            if desc.Format != DXGI_FORMAT_B8G8R8A8_UNORM {
                return Err(windows::core::Error::new(
                    windows::core::HRESULT(0x80004005u32 as i32),
                    "Unexpected capture pixel format",
                ));
            }
            self.context.CopyResource(staging, &texture);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            let ratio = (640.0 / size.Width as f64)
                .min(480.0 / size.Height as f64)
                .min(1.0);
            let w = (size.Width as f64 * ratio).max(1.0) as i32;
            let h = (size.Height as f64 * ratio).max(1.0) as i32;
            let mut pixels = vec![0; w as usize * h as usize * 4];
            for y in 0..h as usize {
                for x in 0..w as usize {
                    let src = (y * size.Height as usize / h as usize) * map.RowPitch as usize
                        + (x * size.Width as usize / w as usize) * 4;
                    std::ptr::copy_nonoverlapping(
                        (map.pData as *const u8).add(src),
                        pixels.as_mut_ptr().add((y * w as usize + x) * 4),
                        4,
                    );
                }
            }
            self.context.Unmap(staging, 0);
            Ok(Some((w, h, pixels)))
        })();
        let size = frame.ContentSize();
        let closed = frame.Close();
        closed?;
        if let Ok(size) = size {
            if size.Width > 0 && size.Height > 0 && size != self.size {
                self.pool.Recreate(
                    &self.winrt,
                    DirectXPixelFormat::B8G8R8A8UIntNormalized,
                    2,
                    size,
                )?;
                self.size = size;
                self.staging = None;
            }
        }
        result
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn samples_distinguish_new_frames_from_changed_pixels() {
        let mut f = Frames::default();
        f.update(1, 1, vec![0; 4]);
        f.update(1, 1, vec![0; 4]);
        assert_eq!((f.samples, f.changes), (2, 1));
        f.update(1, 1, vec![1; 4]);
        assert_eq!((f.samples, f.changes), (3, 2));
        f.update(2, 1, vec![1; 8]);
        assert_eq!(f.changes, 3);
        assert_eq!(f.pixels.len(), 8);
    }
}
