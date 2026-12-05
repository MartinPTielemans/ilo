use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Point, Window, point,
};

pub fn scaled(child: impl IntoElement, factor: f32, origin: Point<Pixels>) -> Scaled {
    Scaled {
        child: child.into_any_element(),
        factor,
        origin: Origin::At(origin),
    }
}

pub fn scaled_from_top(child: impl IntoElement, factor: f32) -> Scaled {
    Scaled {
        child: child.into_any_element(),
        factor,
        origin: Origin::Top,
    }
}

pub fn scaled_from_bottom(child: impl IntoElement, factor: f32) -> Scaled {
    Scaled {
        child: child.into_any_element(),
        factor,
        origin: Origin::Bottom,
    }
}

pub struct Scaled {
    child: AnyElement,
    factor: f32,
    origin: Origin,
}

enum Origin {
    At(Point<Pixels>),
    Top,
    Bottom,
}

impl IntoElement for Scaled {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Scaled {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let factor = crate::motion::scale(self.factor, cx);
        if factor == 1. {
            return self.child.paint(window, cx);
        }
        let origin = match self.origin {
            Origin::At(origin) => origin,
            Origin::Top => point(bounds.center().x, bounds.top()),
            Origin::Bottom => point(bounds.center().x, bounds.bottom()),
        };
        crate::glass::scaled(factor, origin, || {
            window.with_scale(factor, origin, |window| self.child.paint(window, cx))
        });
    }
}
