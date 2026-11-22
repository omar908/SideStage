//! Minimal documented Direct2D effect interop for localized compositor blur.
use windows::{
    core::{implement, Interface, Result, GUID, HSTRING, PCWSTR},
    Foundation::{IPropertyValue, PropertyValue},
    Graphics::Effects::{
        IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectSource_Impl, IGraphicsEffect_Impl,
    },
    Win32::{
        Foundation::E_INVALIDARG,
        Graphics::Direct2D::CLSID_D2D1GaussianBlur,
        System::WinRT::Graphics::Direct2D::{
            IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl,
            GRAPHICS_EFFECT_PROPERTY_MAPPING,
        },
    },
};
#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct Blur {
    source: IGraphicsEffectSource,
}
impl IGraphicsEffectSource_Impl for Blur_Impl {}
impl IGraphicsEffect_Impl for Blur_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(HSTRING::from("LocalBlur"))
    }
    fn SetName(&self, _: &HSTRING) -> Result<()> {
        Ok(())
    }
}
impl IGraphicsEffectD2D1Interop_Impl for Blur_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(CLSID_D2D1GaussianBlur)
    }
    fn GetNamedPropertyMapping(
        &self,
        _: &PCWSTR,
        _: *mut u32,
        _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
    ) -> Result<()> {
        Err(E_INVALIDARG.into())
    }
    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(3)
    }
    fn GetProperty(&self, index: u32) -> Result<IPropertyValue> {
        match index {
            0 => PropertyValue::CreateSingle(3.)?.cast(),
            // Balanced optimization; hard borders avoid a blurred halo outside the backing.
            1 | 2 => PropertyValue::CreateUInt32(1)?.cast(),
            _ => Err(E_INVALIDARG.into()),
        }
    }
    fn GetSource(&self, index: u32) -> Result<IGraphicsEffectSource> {
        if index == 0 {
            Ok(self.source.clone())
        } else {
            Err(E_INVALIDARG.into())
        }
    }
    fn GetSourceCount(&self) -> Result<u32> {
        Ok(1)
    }
}
pub fn gaussian(source: IGraphicsEffectSource) -> IGraphicsEffect {
    Blur { source }.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gaussian_graph_exposes_valid_properties_and_rejects_invalid_indices() {
        unsafe {
            windows::Win32::System::WinRT::RoInitialize(
                windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED,
            )
            .unwrap();
            let _apartment = crate::backdrop::Apartment;
            let source = windows::UI::Composition::CompositionEffectSourceParameter::Create(
                &HSTRING::from("Behind"),
            )
            .unwrap();
            let graph = gaussian(source.cast().unwrap());
            let interop: IGraphicsEffectD2D1Interop = graph.cast().unwrap();
            assert_eq!(interop.GetEffectId().unwrap(), CLSID_D2D1GaussianBlur);
            assert_eq!(interop.GetPropertyCount().unwrap(), 3);
            assert_eq!(interop.GetProperty(0).unwrap().GetSingle().unwrap(), 3.);
            assert_eq!(interop.GetProperty(2).unwrap().GetUInt32().unwrap(), 1);
            assert_eq!(interop.GetSourceCount().unwrap(), 1);
            assert!(interop.GetSource(0).is_ok());
            assert!(interop.GetSource(1).is_err());
            assert!(interop.GetProperty(3).is_err());
        }
    }
}
