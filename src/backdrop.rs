//! Local compositor backings. No whole-window Acrylic preset or activation policy.
mod effect;
use std::{cell::RefCell, rc::Rc};
use windows::{
    core::{Interface, Result, HSTRING},
    System::{DispatcherQueue, DispatcherQueueController},
    Win32::{
        Foundation::HWND,
        System::WinRT::{
            Composition::ICompositorDesktopInterop, CreateDispatcherQueueController,
            DispatcherQueueOptions, RoInitialize, RoUninitialize, DQTAT_COM_STA,
            DQTYPE_THREAD_CURRENT, RO_INIT_SINGLETHREADED,
        },
    },
    UI::Composition::{
        CompositionEffectBrush, CompositionEffectSourceParameter, Compositor, ContainerVisual,
        Desktop::DesktopWindowTarget, SpriteVisual,
    },
};
use windows_numerics::{Vector2, Vector3};
use windows_sys::Win32::Foundation::RECT;
thread_local! { static RUNTIME: RefCell<Option<Rc<Runtime>>> = const { RefCell::new(None) }; }
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            RoUninitialize();
        }
    }
}
struct Runtime {
    compositor: Compositor,
    _queue: Option<DispatcherQueueController>,
    _apartment: Apartment,
}
impl Runtime {
    fn shared() -> Result<Rc<Self>> {
        RUNTIME.with(|slot| {
            if let Some(runtime) = slot.borrow().as_ref() {
                return Ok(runtime.clone());
            }
            // Queue/compositor live for the UI thread, across per-window/theme rebuilds.
            unsafe {
                RoInitialize(RO_INIT_SINGLETHREADED)?;
            }
            let apartment = Apartment;
            let queue = if DispatcherQueue::GetForCurrentThread().is_ok() {
                None
            } else {
                Some(unsafe {
                    CreateDispatcherQueueController(DispatcherQueueOptions {
                        dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
                        threadType: DQTYPE_THREAD_CURRENT,
                        apartmentType: DQTAT_COM_STA,
                    })?
                })
            };
            let runtime = Rc::new(Self {
                compositor: Compositor::new()?,
                _queue: queue,
                _apartment: apartment,
            });
            *slot.borrow_mut() = Some(runtime.clone());
            Ok(runtime)
        })
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        let _ = self.compositor.Close();
        if let Some(queue) = &self._queue {
            let _ = queue.ShutdownQueueAsync();
        }
    }
}
pub struct Layer {
    target: DesktopWindowTarget,
    root: ContainerVisual,
    brush: CompositionEffectBrush,
    sprites: Vec<SpriteVisual>,
    rects: Vec<[i32; 4]>,
    runtime: Rc<Runtime>,
}
impl Layer {
    pub fn new(window: windows_sys::Win32::Foundation::HWND) -> Result<Self> {
        let runtime = Runtime::shared()?;
        let compositor = &runtime.compositor;
        let root = compositor.CreateContainerVisual()?;
        let source = CompositionEffectSourceParameter::Create(&HSTRING::from("Behind"))?;
        let factory = compositor.CreateEffectFactory(&effect::gaussian(source.cast()?))?;
        let brush = factory.CreateBrush()?;
        brush.SetSourceParameter(
            &HSTRING::from("Behind"),
            &compositor.CreateHostBackdropBrush()?,
        )?;
        let interop: ICompositorDesktopInterop = compositor.cast()?;
        // Under GDI text/controls and DWM thumbnails; no additional input HWND.
        let target = unsafe { interop.CreateDesktopWindowTarget(HWND(window), false)? };
        if let Err(error) = target.SetRoot(&root) {
            let _ = target.Close();
            return Err(error);
        }
        Ok(Self {
            target,
            root,
            brush,
            sprites: Vec::new(),
            rects: Vec::new(),
            runtime,
        })
    }
    pub fn update(&mut self, rects: &[RECT]) -> Result<()> {
        let rects = backing_rects(rects);
        if rects == self.rects {
            return Ok(());
        }
        let children = self.root.Children()?;
        while self.sprites.len() < rects.len() {
            let sprite = self.runtime.compositor.CreateSpriteVisual()?;
            sprite.SetBrush(&self.brush)?;
            children.InsertAtTop(&sprite)?;
            self.sprites.push(sprite);
        }
        while self.sprites.len() > rects.len() {
            if let Some(sprite) = self.sprites.pop() {
                children.Remove(&sprite)?;
            }
        }
        for (sprite, r) in self.sprites.iter().zip(&rects) {
            sprite.SetOffset(Vector3 {
                X: r[0] as f32,
                Y: r[1] as f32,
                Z: 0.,
            })?;
            sprite.SetSize(Vector2 {
                X: (r[2] - r[0]) as f32,
                Y: (r[3] - r[1]) as f32,
            })?;
        }
        self.rects = rects;
        Ok(())
    }
}
impl Drop for Layer {
    fn drop(&mut self) {
        let _ = self.target.Close();
    }
}
fn backing_rects(rects: &[RECT]) -> Vec<[i32; 4]> {
    let mut result = Vec::new();
    for r in rects {
        let r = [r.left, r.top, r.right, r.bottom];
        if r[2] > r[0] && r[3] > r[1] && !result.contains(&r) {
            result.push(r);
        }
    }
    result
        .iter()
        .filter(|r| {
            !result.iter().any(|other| {
                other != *r
                    && other[0] <= r[0]
                    && other[1] <= r[1]
                    && other[2] >= r[2]
                    && other[3] >= r[3]
            })
        })
        .copied()
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_nonempty_backings_enter_the_visual_tree() {
        let rect = RECT {
            left: 10,
            top: 20,
            right: 140,
            bottom: 50,
        };
        assert_eq!(
            backing_rects(&[
                rect,
                rect,
                RECT {
                    left: 20,
                    top: 25,
                    right: 50,
                    bottom: 40
                },
                RECT::default()
            ]),
            vec![[10, 20, 140, 50]]
        );
        assert!(backing_rects(&[]).is_empty());
    }
}
