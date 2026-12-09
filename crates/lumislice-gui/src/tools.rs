use crate::i18n::Text;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Open,
    SaveProject,
    Undo,
    Redo,
    Duplicate,
    Delete,
    Move,
    Rotate,
    Scale,
    DropOnPlate,
    AutoArrange,
    Hollow,
    Supports,
    ManualSupports,
    Slice,
    Export,
    ResetView,
    Exit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarTool {
    Open,
    SaveProject,
    Undo,
    Redo,
    Move,
    Rotate,
    Scale,
    DropOnPlate,
    AutoArrange,
    Hollow,
    Supports,
    ManualSupports,
    Slice,
    Export,
}

impl ToolbarTool {
    pub fn command(self) -> Command {
        match self {
            Self::Open => Command::Open,
            Self::SaveProject => Command::SaveProject,
            Self::Undo => Command::Undo,
            Self::Redo => Command::Redo,
            Self::Move => Command::Move,
            Self::Rotate => Command::Rotate,
            Self::Scale => Command::Scale,
            Self::DropOnPlate => Command::DropOnPlate,
            Self::AutoArrange => Command::AutoArrange,
            Self::Hollow => Command::Hollow,
            Self::Supports => Command::Supports,
            Self::ManualSupports => Command::ManualSupports,
            Self::Slice => Command::Slice,
            Self::Export => Command::Export,
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Open => "+",
            Self::SaveProject => "S",
            Self::Undo => "<",
            Self::Redo => ">",
            Self::Move => "M",
            Self::Rotate => "R",
            Self::Scale => "%",
            Self::DropOnPlate => "v",
            Self::AutoArrange => "#",
            Self::Hollow => "O",
            Self::Supports => "T",
            Self::ManualSupports => "P",
            Self::Slice => "=",
            Self::Export => "E",
        }
    }

    pub fn label(self) -> Text {
        match self {
            Self::Open => Text::OpenModel,
            Self::SaveProject => Text::SaveProject,
            Self::Undo => Text::Undo,
            Self::Redo => Text::Redo,
            Self::Move => Text::Move,
            Self::Rotate => Text::Rotate,
            Self::Scale => Text::Scale,
            Self::DropOnPlate => Text::DropOnPlate,
            Self::AutoArrange => Text::AutoArrange,
            Self::Hollow => Text::Hollow,
            Self::Supports => Text::Supports,
            Self::ManualSupports => Text::ManualSupports,
            Self::Slice => Text::Slice,
            Self::Export => Text::Export,
        }
    }

    pub fn hint(self) -> Text {
        match self {
            Self::Open => Text::OpenModelHint,
            Self::SaveProject => Text::SaveProjectHint,
            Self::Undo => Text::UndoHint,
            Self::Redo => Text::RedoHint,
            Self::Move => Text::MoveToolHint,
            Self::Rotate => Text::RotateToolHint,
            Self::Scale => Text::ScaleToolHint,
            Self::DropOnPlate => Text::DropOnPlateHint,
            Self::AutoArrange => Text::AutoArrangeHint,
            Self::Hollow => Text::HollowHint,
            Self::Supports => Text::SupportsHint,
            Self::ManualSupports => Text::ManualSupportsHint,
            Self::Slice => Text::SliceHint,
            Self::Export => Text::ExportHint,
        }
    }

    pub fn shortcut(self) -> &'static str {
        match self {
            Self::Open => "Ctrl+O",
            Self::SaveProject => "Ctrl+S",
            Self::Undo => "Ctrl+Z",
            Self::Redo => "Ctrl+Shift+Z / Ctrl+Y",
            Self::Move => "M",
            Self::Rotate => "R",
            Self::Scale => "S",
            Self::DropOnPlate => "B",
            Self::AutoArrange => "A",
            Self::Hollow => "H",
            Self::Supports => "T",
            Self::ManualSupports => "P",
            Self::Slice => "Ctrl+Enter",
            Self::Export => "Ctrl+E",
        }
    }
}

const FILE_TOOLS: &[ToolbarTool] = &[ToolbarTool::Open, ToolbarTool::SaveProject];
const HISTORY_TOOLS: &[ToolbarTool] = &[ToolbarTool::Undo, ToolbarTool::Redo];
const TRANSFORM_TOOLS: &[ToolbarTool] = &[
    ToolbarTool::Move,
    ToolbarTool::Rotate,
    ToolbarTool::Scale,
    ToolbarTool::DropOnPlate,
    ToolbarTool::AutoArrange,
];
const MESH_TOOLS: &[ToolbarTool] = &[
    ToolbarTool::Hollow,
    ToolbarTool::Supports,
    ToolbarTool::ManualSupports,
];
const OUTPUT_TOOLS: &[ToolbarTool] = &[ToolbarTool::Slice, ToolbarTool::Export];

pub const TOOLBAR_GROUPS: [&[ToolbarTool]; 5] = [
    FILE_TOOLS,
    HISTORY_TOOLS,
    TRANSFORM_TOOLS,
    MESH_TOOLS,
    OUTPUT_TOOLS,
];
pub const TOOLBAR_GROUP_SIZES: [usize; 5] = [2, 2, 5, 3, 2];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Language;

    #[test]
    fn every_toolbar_icon_has_localized_tooltip_and_shortcut() {
        for tool in TOOLBAR_GROUPS.into_iter().flatten() {
            for language in [Language::Russian, Language::English] {
                assert!(!tool.label().get(language).is_empty());
                assert!(!tool.hint().get(language).is_empty());
            }
            assert!(!tool.icon().is_empty());
            assert!(!tool.shortcut().is_empty());
        }
    }
}
