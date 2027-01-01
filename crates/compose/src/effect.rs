//! Minimal effect graph nodes for `CompositionEffectFactory`: the compositor only needs to be
//! told which Direct2D effect it is and what its properties are.
use windows::core::*;
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Effects::{IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectSource_Impl, IGraphicsEffect_Impl};
use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::System::WinRT::Graphics::Direct2D::*;

pub enum Value {
    F32(f32),
    U32(u32),
    Bool(bool),
    Color([f32; 20]),
}

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
pub struct Effect {
    id: GUID,
    values: Vec<Value>,
    source: IGraphicsEffectSource,
    second: Option<IGraphicsEffectSource>,
}

impl Effect {
    /// RustyFiles uses Rec.709 luminance and permits values beyond the
    /// built-in D2D saturation effect's upper limit of 2.0.
    pub fn glass_grade(source: IGraphicsEffectSource, amount: f32) -> IGraphicsEffect {
        let mut matrix = [0.; 20];
        for (row, weight) in [0.2126, 0.7152, 0.0722].into_iter().enumerate() {
            for col in 0..3 {
                matrix[row * 4 + col] = (1. - amount) * weight + if row == col { amount } else { 0. };
            }
        }
        matrix[15] = 1.;
        Effect {
            id: CLSID_D2D1ColorMatrix,
            values: vec![Value::Color(matrix), Value::U32(1), Value::Bool(true)],
            source,
            second: None,
        }.into()
    }

    pub fn saturation(source: IGraphicsEffectSource, amount: f32) -> IGraphicsEffect {
        Effect { id: CLSID_D2D1Saturation, values: vec![Value::F32(amount)], source, second: None }.into()
    }
    /// Sample the red and cyan channels at different focal depths. Windows
    /// forbids translating a host backdrop, but supports channel-specific blur.
    pub fn prism(red: IGraphicsEffectSource, cyan: IGraphicsEffectSource, sigma: f32) -> Result<IGraphicsEffect> {
        fn channel(source: IGraphicsEffectSource, sigma: f32, red: bool) -> Result<IGraphicsEffectSource> {
            let source = if red { Effect::blur(source, sigma).cast()? } else { source };
            let mut matrix = [0.; 20];
            matrix[0] = if red { 1. } else { 0. };
            matrix[5] = 1. - matrix[0];
            matrix[10] = matrix[5];
            matrix[15] = 1.;
            let filtered: IGraphicsEffect = Effect {
                id: CLSID_D2D1ColorMatrix,
                values: vec![Value::Color(matrix), Value::U32(1), Value::Bool(true)],
                source,
                second: None,
            }.into();
            filtered.cast()
        }
        Ok(Effect {
            id: CLSID_D2D1Composite,
            values: vec![Value::U32(Common::D2D1_COMPOSITE_MODE_PLUS.0 as u32)],
            source: channel(red, sigma, true)?,
            second: Some(channel(cyan, 0., false)?),
        }.into())
    }
    pub fn blur(source: IGraphicsEffectSource, sigma: f32) -> IGraphicsEffect {
        // Deviation, optimisation (balanced), border (hard: no transparent edge creeping in).
        Effect { id: CLSID_D2D1GaussianBlur, values: vec![Value::F32(sigma), Value::U32(1), Value::U32(1)], source, second: None }.into()
    }
}

impl IGraphicsEffect_Impl for Effect_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(HSTRING::new())
    }
    fn SetName(&self, _: &HSTRING) -> Result<()> {
        Ok(())
    }
}
impl IGraphicsEffectSource_Impl for Effect_Impl {}
impl IGraphicsEffectD2D1Interop_Impl for Effect_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(self.id)
    }
    fn GetNamedPropertyMapping(&self, _: &PCWSTR, _: *mut u32, _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING) -> Result<()> {
        Err(E_INVALIDARG.into())
    }
    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(self.values.len() as u32)
    }
    fn GetProperty(&self, i: u32) -> Result<IPropertyValue> {
        match self.values.get(i as usize) {
            Some(Value::F32(v)) => PropertyValue::CreateSingle(*v)?.cast(),
            Some(Value::U32(v)) => PropertyValue::CreateUInt32(*v)?.cast(),
            Some(Value::Bool(v)) => PropertyValue::CreateBoolean(*v)?.cast(),
            Some(Value::Color(v)) => PropertyValue::CreateSingleArray(v)?.cast(),
            None => Err(E_INVALIDARG.into()),
        }
    }
    fn GetSource(&self, i: u32) -> Result<IGraphicsEffectSource> {
        match i {
            0 => Ok(self.source.clone()),
            1 => self.second.clone().ok_or_else(|| E_INVALIDARG.into()),
            _ => Err(E_INVALIDARG.into()),
        }
    }
    fn GetSourceCount(&self) -> Result<u32> {
        Ok(1 + u32::from(self.second.is_some()))
    }
}
