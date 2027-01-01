//! Puts Direct2D drawing into a window through DirectComposition, the only way
//! that shows up inside Explorer's desktop on current versions of Windows 11.

use windows::{
    Win32::{
        Foundation::{HMODULE, HWND},
        Graphics::{
            Direct2D::{Common::*, *},
            Direct3D::{D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP},
            Direct3D11::*,
            DirectComposition::*,
            Dxgi::{Common::*, *},
        },
    },
    core::{Interface, Result},
};

pub struct Surface {
    swap: IDXGISwapChain1,
    pub draw: ID2D1DeviceContext,
    width: u32,
    // These keep the picture attached to the window.
    _comp: IDCompositionDevice,
    _target: IDCompositionTarget,
    _visual: IDCompositionVisual,
}

fn device(kind: D3D_DRIVER_TYPE) -> Result<ID3D11Device> {
    let mut d = None;
    unsafe {
        D3D11CreateDevice(None, kind, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, None)?;
    }
    Ok(d.unwrap())
}

/// Has the drawing land in the window's next picture.
fn aim(swap: &IDXGISwapChain1, draw: &ID2D1DeviceContext) -> Result<()> {
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        ..Default::default()
    };
    unsafe {
        // Under Direct3D 11, buffer 0 is always the one to draw next.
        let back = draw.CreateBitmapFromDxgiSurface(&swap.GetBuffer::<IDXGISurface>(0)?, Some(&props))?;
        draw.SetTarget(&back);
    }
    Ok(())
}

impl Surface {
    pub fn new(d2d: &ID2D1Factory1, hwnd: HWND, width: u32, height: u32) -> Result<Self> {
        unsafe {
            let gpu: IDXGIDevice = device(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| device(D3D_DRIVER_TYPE_WARP))?.cast()?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: width,
                Height: height,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_IGNORE,
                ..Default::default()
            };
            let swap = gpu.GetAdapter()?.GetParent::<IDXGIFactory2>()?.CreateSwapChainForComposition(&gpu, &desc, None)?;

            let draw = d2d.CreateDevice(&gpu)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            aim(&swap, &draw)?;

            let comp: IDCompositionDevice = DCompositionCreateDevice(&gpu)?;
            let target = comp.CreateTargetForHwnd(hwnd, true)?;
            let visual = comp.CreateVisual()?;
            visual.SetContent(&swap)?;
            target.SetRoot(&visual)?;
            comp.Commit()?;
            Ok(Surface { swap, draw, width, _comp: comp, _target: target, _visual: visual })
        }
    }

    pub fn width(&self) -> f32 {
        self.width as f32
    }

    /// Changes the size of the picture. The width given to `new` still counts for `width`.
    pub fn resize(&self, width: u32, height: u32) -> Result<()> {
        unsafe {
            // The old picture has to be let go of first.
            self.draw.SetTarget(None);
            self.swap.ResizeBuffers(0, width, height, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
        }
        aim(&self.swap, &self.draw)
    }

    /// Runs `scene` and shows the result. Fails when the graphics device was lost.
    pub fn paint(&self, scene: impl FnOnce()) -> Result<()> {
        unsafe {
            self.draw.BeginDraw();
            scene();
            self.draw.EndDraw(None, None)?;
            self.swap.Present(1, DXGI_PRESENT(0)).ok()
        }
    }
}
