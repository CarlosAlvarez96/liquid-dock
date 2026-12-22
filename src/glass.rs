//! Pincel que muestra lo que hay detrás de la ventana, desenfocado por el compositor de Windows.
use windows::core::Result;
use windows::UI::Composition::{CompositionBrush, Compositor};
use windows::core::Interface;

pub fn backdrop(c: &Compositor) -> Result<CompositionBrush> {
    c.CreateHostBackdropBrush()?.cast()
}
