#[derive(Debug, Clone)]
pub struct RadiusTokens {
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
}

#[derive(Debug, Clone)]
pub struct SpaceTokens {
    pub s0: f32,
    pub s1: f32,
    pub s2: f32,
    pub s3: f32,
    pub s4: f32,
    pub s5: f32,
    pub s6: f32,
}

#[derive(Debug, Clone)]
pub struct ControlHeightTokens {
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
}

#[derive(Debug, Clone)]
pub struct IconSizeTokens {
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
}

#[derive(Debug, Clone)]
pub struct BorderWidthTokens {
    pub hairline: f32,
    pub default: f32,
}

#[derive(Debug, Clone)]
pub struct OpacityTokens {
    pub disabled: f32,
    pub subtle: f32,
}

#[derive(Debug, Clone)]
pub struct FocusRingTokens {
    pub width: f32,
}

#[derive(Debug, Clone)]
pub struct TransitionTokens {
    pub fast_ms: u64,
    pub minimal: bool,
}

#[derive(Debug, Clone)]
pub struct DensityTokens {
    pub radius: RadiusTokens,
    pub space: SpaceTokens,
    pub control_height: ControlHeightTokens,
    pub icon: IconSizeTokens,
    pub border_width: BorderWidthTokens,
    pub opacity: OpacityTokens,
    pub focus_ring: FocusRingTokens,
    pub transition: TransitionTokens,
}

impl DensityTokens {
    pub fn compact() -> Self {
        Self {
            radius: RadiusTokens {
                xs: 2.0,
                sm: 4.0,
                md: 6.0,
            },
            space: SpaceTokens {
                s0: 0.0,
                s1: 2.0,
                s2: 4.0,
                s3: 6.0,
                s4: 8.0,
                s5: 12.0,
                s6: 16.0,
            },
            control_height: ControlHeightTokens {
                xs: 20.0,
                sm: 24.0,
                md: 28.0,
            },
            icon: IconSizeTokens {
                xs: 12.0,
                sm: 14.0,
                md: 16.0,
            },
            border_width: BorderWidthTokens {
                hairline: 1.0,
                default: 1.0,
            },
            opacity: OpacityTokens {
                disabled: 0.5,
                subtle: 0.82,
            },
            focus_ring: FocusRingTokens { width: 1.0 },
            transition: TransitionTokens {
                fast_ms: 90,
                minimal: true,
            },
        }
    }

    pub fn windows95() -> Self {
        Self {
            radius: RadiusTokens {
                xs: 0.0,
                sm: 0.0,
                md: 0.0,
            },
            space: SpaceTokens {
                s0: 0.0,
                s1: 2.0,
                s2: 4.0,
                s3: 6.0,
                s4: 8.0,
                s5: 12.0,
                s6: 16.0,
            },
            control_height: ControlHeightTokens {
                xs: 20.0,
                sm: 24.0,
                md: 30.0,
            },
            icon: IconSizeTokens {
                xs: 12.0,
                sm: 14.0,
                md: 16.0,
            },
            border_width: BorderWidthTokens {
                hairline: 1.0,
                default: 1.0,
            },
            opacity: OpacityTokens {
                disabled: 0.6,
                subtle: 0.9,
            },
            focus_ring: FocusRingTokens { width: 1.0 },
            transition: TransitionTokens {
                fast_ms: 0,
                minimal: true,
            },
        }
    }
}
