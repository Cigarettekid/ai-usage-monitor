//! Shared GPU objects: one D3D11 device, one D2D device context, one DComp device.

use windows::Win32::Foundation::{HMODULE, POINT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1DeviceContext, ID2D1Factory1,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionSurface,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWriteCreateFactory, IDWriteFactory,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM,
};
use windows::Win32::Graphics::Dxgi::{IDXGIDevice, IDXGISurface};
use windows::core::{Interface, Result};
use windows_numerics::Matrix3x2;

pub struct Gfx {
    pub d2d_factory: ID2D1Factory1,
    pub dc: ID2D1DeviceContext,
    pub dcomp: IDCompositionDevice,
    pub dwrite: IDWriteFactory,
    _d3d: ID3D11Device,
}

fn create_d3d(kind: D3D_DRIVER_TYPE) -> Result<ID3D11Device> {
    let mut dev = None;
    // SAFETY: out-pointer to a local Option.
    unsafe {
        D3D11CreateDevice(
            None,
            kind,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut dev),
            None,
            None,
        )?;
    }
    Ok(dev.expect("device"))
}

impl Gfx {
    /// `warp`: render with the software rasterizer instead of loading the GPU driver
    /// into this process (I-004 memory comparison).
    pub fn new(warp: bool) -> Result<Self> {
        let d3d = if warp {
            create_d3d(D3D_DRIVER_TYPE_WARP)?
        } else {
            create_d3d(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| create_d3d(D3D_DRIVER_TYPE_WARP))?
        };
        let dxgi: IDXGIDevice = d3d.cast()?;
        // SAFETY: standard factory creation; all outputs are owned COM pointers.
        unsafe {
            let d2d_factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2d_device = d2d_factory.CreateDevice(&dxgi)?;
            let dc = d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let dcomp: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            Ok(Self {
                d2d_factory,
                dc,
                dcomp,
                dwrite,
                _d3d: d3d,
            })
        }
    }

    pub fn surface(&self, w: u32, h: u32) -> Result<IDCompositionSurface> {
        // SAFETY: dimensions are clamped to at least one pixel.
        unsafe {
            self.dcomp.CreateSurface(
                w.max(1),
                h.max(1),
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_PREMULTIPLIED,
            )
        }
    }

    /// Draws into a whole DComp surface in DIPs at `dpi`. The closure receives the
    /// device context with the surface update offset already applied.
    pub fn draw(
        &self,
        surface: &IDCompositionSurface,
        dpi: f32,
        f: impl FnOnce(&ID2D1DeviceContext),
    ) -> Result<()> {
        // SAFETY: BeginDraw/EndDraw are paired; the target is released before EndDraw.
        unsafe {
            let mut offset = POINT::default();
            let dxgi_surface: IDXGISurface = surface.BeginDraw(None, &mut offset)?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: dpi,
                dpiY: dpi,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                colorContext: std::mem::ManuallyDrop::new(None),
            };
            let bitmap = self
                .dc
                .CreateBitmapFromDxgiSurface(&dxgi_surface, Some(&props))?;
            self.dc.SetTarget(&bitmap);
            self.dc.SetDpi(dpi, dpi);
            self.dc.BeginDraw();
            let s = 96.0 / dpi;
            self.dc.SetTransform(&Matrix3x2::translation(
                offset.x as f32 * s,
                offset.y as f32 * s,
            ));
            self.dc.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
            f(&self.dc);
            let r = self.dc.EndDraw(None, None);
            self.dc.SetTarget(None);
            surface.EndDraw()?;
            r
        }
    }
}
