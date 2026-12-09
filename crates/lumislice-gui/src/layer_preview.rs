use eframe::egui;
use lumislice_core::Layer;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayerSelection {
    number: u32,
}

impl LayerSelection {
    pub fn number(self, layer_count: usize) -> Option<u32> {
        clamped_layer_number(self.number, layer_count)
    }

    pub fn index(self, layer_count: usize) -> Option<usize> {
        usize::try_from(self.number(layer_count)? - 1).ok()
    }

    pub fn set_number(&mut self, requested: u32, layer_count: usize) {
        if let Some(number) = clamped_layer_number(requested, layer_count) {
            self.number = number;
        }
    }
}

pub fn clamped_layer_number(requested: u32, layer_count: usize) -> Option<u32> {
    let layer_count = u32::try_from(layer_count).ok()?;
    if layer_count == 0 {
        None
    } else {
        Some(requested.clamp(1, layer_count))
    }
}

pub fn selected_layer(layers: &[Layer], selection: LayerSelection) -> Option<&Layer> {
    layers.get(selection.index(layers.len())?)
}

pub fn layer_color_image(layer: &Layer) -> Option<egui::ColorImage> {
    let image = &layer.image;
    let size = [image.width as usize, image.height as usize];
    let pixel_count = size[0].checked_mul(size[1])?;
    if image.width == 0 || image.height == 0 || image.pixels.len() != pixel_count {
        return None;
    }
    Some(egui::ColorImage::from_gray(size, &image.pixels))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumislice_core::{LayerImage, LayerParams};

    fn layer(number: u8, z_mm: f32) -> Layer {
        Layer {
            image: LayerImage {
                width: 2,
                height: 1,
                pixels: vec![0, number],
            },
            z_mm,
            params: LayerParams {
                exposure_s: 2.0,
                lift_height_mm: 5.0,
                lift_speed_mm_min: 60.0,
                retract_speed_mm_min: 120.0,
                light_off_delay_s: 0.0,
            },
        }
    }

    #[test]
    fn layer_selection_is_clamped_to_available_layers() {
        let layers = vec![layer(10, 0.05), layer(20, 0.10), layer(30, 0.15)];
        let mut selection = LayerSelection::default();
        assert_eq!(selection.number(layers.len()), Some(1));
        assert_eq!(selected_layer(&layers, selection).unwrap().z_mm, 0.05);

        selection.set_number(2, layers.len());
        assert_eq!(selection.index(layers.len()), Some(1));
        selection.set_number(u32::MAX, layers.len());
        assert_eq!(selection.number(layers.len()), Some(3));
        selection.set_number(0, layers.len());
        assert_eq!(selection.number(layers.len()), Some(1));

        assert_eq!(selection.number(0), None);
        assert!(selected_layer(&[], selection).is_none());
    }

    #[test]
    fn selected_layer_bitmap_is_decoded_on_demand_as_grayscale() {
        let layers = vec![layer(10, 0.05), layer(128, 0.10)];
        let mut selection = LayerSelection::default();
        selection.set_number(2, layers.len());
        let selected = selected_layer(&layers, selection).unwrap();
        assert_eq!(selected.z_mm, 0.10);
        assert_eq!(selected.image.pixels, vec![0, 128]);

        let image = layer_color_image(selected).unwrap();
        assert_eq!(image.resolution(), [2, 1]);
        assert_eq!(
            image.pixels(),
            vec![egui::Color32::from_gray(0), egui::Color32::from_gray(128)]
        );
    }

    #[test]
    fn malformed_layer_bitmap_is_not_decoded() {
        let mut selected = layer(255, 0.05);
        selected.image.pixels.pop();
        assert!(layer_color_image(&selected).is_none());
        selected.image.width = 0;
        selected.image.pixels.clear();
        assert!(layer_color_image(&selected).is_none());
    }
}
