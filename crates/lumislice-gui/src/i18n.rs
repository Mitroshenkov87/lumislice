#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    Russian,
    English,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Text {
    Ready,
    File,
    Edit,
    View,
    Help,
    Language,
    SaveProject,
    SaveProjectHint,
    SaveProjectStub,
    Exit,
    Move,
    Rotate,
    ModelScene,
    SliceExport,
    Overflow,
    OverflowHint,
    OpenModel,
    OpenModelHint,
    Printer,
    PrinterHint,
    Vendor,
    VendorHint,
    AllVendors,
    Model,
    Models,
    ModelListHint,
    NoModel,
    Triangles,
    Dimensions,
    Transform,
    Position,
    PositionHint,
    Rotation,
    RotationHint,
    Scale,
    ScaleHint,
    MoveHint,
    ResetRotation,
    ResetRotationHint,
    ResetScale,
    ResetScaleHint,
    ScaleDownHint,
    ScaleUpHint,
    DropOnPlate,
    DropOnPlateHint,
    AutoArrange,
    AutoArrangeHint,
    Duplicate,
    DuplicateHint,
    Delete,
    DeleteHint,
    Undo,
    UndoHint,
    Redo,
    RedoHint,
    SliceScope,
    SliceScopeHint,
    ActiveModel,
    AllModels,
    WallThickness,
    WallThicknessHint,
    Drain,
    DrainHint,
    Hollow,
    HollowHint,
    Supports,
    SupportsHint,
    SupportLevel,
    SupportLevelHint,
    Light,
    Medium,
    Heavy,
    Slice,
    SliceHint,
    LayerHeight,
    LayerHeightHint,
    PrintSettings,
    ProjectProfileHint,
    Resin,
    ResinHint,
    PrinterProfile,
    ResetPrintSettings,
    ResetPrintSettingsHint,
    Exposure,
    ExposureHint,
    BottomLayers,
    BottomLayersHint,
    BottomExposure,
    BottomExposureHint,
    TransitionLayers,
    TransitionLayersHint,
    LiftHeight,
    LiftHeightHint,
    LiftSpeed,
    LiftSpeedHint,
    RetractSpeed,
    RetractSpeedHint,
    LightOffDelay,
    LightOffDelayHint,
    AntiAliasLevel,
    AntiAliasLevelHint,
    BlurLevel,
    BlurLevelHint,
    Export,
    ExportHint,
    UnsupportedExportHint,
    About,
    AboutHint,
    Theme,
    LanguageHint,
    ResetView,
    ResetViewHint,
    ViewportHint,
    Working,
    ModelLoaded,
    HollowDone,
    SupportsDone,
    SliceDone,
    ExportDone,
    OperationFailed,
    Layers,
    Plate,
    ModelView,
    LayerPreview,
    LayerPreviewHint,
    NoLayerPreview,
    LayerNumber,
    LayerImageInvalid,
    ShowOverhangs,
    ShowOverhangsHint,
    OverhangAngle,
    OverhangAngleHint,
    DetectingOverhangs,
    Overhangs,
    Islands,
}

impl Text {
    pub fn get(self, language: Language) -> &'static str {
        match language {
            Language::Russian => self.ru(),
            Language::English => self.en(),
        }
    }

    fn ru(self) -> &'static str {
        match self {
            Self::Ready => "Готово к работе",
            Self::File => "Файл",
            Self::Edit => "Правка",
            Self::View => "Вид",
            Self::Help => "Справка",
            Self::Language => "Язык интерфейса",
            Self::SaveProject => "Сохранить проект",
            Self::SaveProjectHint => "Сохранить сцену и настройки в файл проекта",
            Self::SaveProjectStub => "Сохранение проекта пока не реализовано",
            Self::Exit => "Выход",
            Self::Move => "Переместить",
            Self::Rotate => "Повернуть",
            Self::ModelScene => "Модель / Сцена",
            Self::SliceExport => "Нарезка / Экспорт",
            Self::Overflow => "Ещё инструменты",
            Self::OverflowHint => "Инструменты, не поместившиеся на панели",
            Self::OpenModel => "Добавить модель",
            Self::OpenModelHint => "Загрузить модель STL, 3MF или OBJ на сцену",
            Self::Printer => "Принтер",
            Self::PrinterHint => "Выбрать принтер из встроенной базы",
            Self::Vendor => "Производитель",
            Self::VendorHint => "Показать модели одного производителя",
            Self::AllVendors => "Все производители",
            Self::Model => "Модель",
            Self::Models => "Модели на сцене",
            Self::ModelListHint => "Выбрать активную модель; клик по объекту в 3D работает так же",
            Self::NoModel => "На сцене нет моделей",
            Self::Triangles => "Треугольники",
            Self::Dimensions => "Размеры, мм",
            Self::Transform => "Трансформации активной модели",
            Self::Position => "Позиция, мм",
            Self::PositionHint => "Позиция центра основания модели на платформе по осям X/Y/Z",
            Self::Rotation => "Поворот, °",
            Self::RotationHint => "Поворот вокруг центра основания: сначала X, затем Y и Z",
            Self::Scale => "Масштаб, %",
            Self::ScaleHint => "Масштаб по каждой оси; 100% — исходный размер",
            Self::MoveHint => "Сместить активную модель на 1 мм по этой оси",
            Self::ResetRotation => "Обнулить поворот",
            Self::ResetRotationHint => "Вернуть поворот 0° по всем осям",
            Self::ResetScale => "Исходный масштаб",
            Self::ResetScaleHint => "Вернуть масштаб 100% по всем осям",
            Self::ScaleDownHint => "Уменьшить модель на 10% по всем осям",
            Self::ScaleUpHint => "Увеличить модель на 10% по всем осям",
            Self::DropOnPlate => "Положить на плиту",
            Self::DropOnPlateHint => {
                "Опустить активную модель так, чтобы её нижняя точка оказалась на Z=0"
            }
            Self::AutoArrange => "Авто-раскладка",
            Self::AutoArrangeHint => "Разложить все модели рядами без наложений и с зазором 2 мм",
            Self::Duplicate => "Дублировать",
            Self::DuplicateHint => "Создать независимую копию активной модели",
            Self::Delete => "Удалить",
            Self::DeleteHint => "Удалить активную модель со сцены; действие можно отменить",
            Self::Undo => "Отменить",
            Self::UndoHint => "Отменить последнее изменение сцены (Ctrl+Z)",
            Self::Redo => "Повторить",
            Self::RedoHint => "Повторить отменённое изменение (Ctrl+Shift+Z или Ctrl+Y)",
            Self::SliceScope => "Нарезать",
            Self::SliceScopeHint => "Выбрать только активную модель или все модели на сцене",
            Self::ActiveModel => "Активную модель",
            Self::AllModels => "Все модели",
            Self::WallThickness => "Стенка, мм",
            Self::WallThicknessHint => "Толщина стенки полой модели",
            Self::Drain => "Дренажные отверстия",
            Self::DrainHint => "Открыть каждую полость в её нижней точке",
            Self::Hollow => "Выдолбить",
            Self::HollowHint => "Создать полость и добавить дренаж при необходимости",
            Self::Supports => "Поддержки",
            Self::SupportsHint => "Добавить поддержки выбранного профиля к активной модели",
            Self::SupportLevel => "Профиль",
            Self::SupportLevelHint => "Выбрать толщину контактов и столбиков",
            Self::Light => "Лёгкие",
            Self::Medium => "Средние",
            Self::Heavy => "Усиленные",
            Self::Slice => "Нарезать",
            Self::SliceHint => "Построить слои в текущих координатах выбранных моделей",
            Self::LayerHeight => "Высота слоя, мм",
            Self::LayerHeightHint => "Высота одного слоя печати: от 0,01 до 0,3 мм",
            Self::PrintSettings => "Настройки печати",
            Self::ProjectProfileHint => {
                "Правки хранятся в профиле проекта и применяются к новой нарезке"
            }
            Self::Resin => "Смола / профиль",
            Self::ResinHint => {
                "Загрузить выдержку, движение и свойства из выбранного профиля смолы"
            }
            Self::PrinterProfile => "Профиль принтера",
            Self::ResetPrintSettings => "Сбросить настройки",
            Self::ResetPrintSettingsHint => {
                "Заново загрузить значения выбранных профилей принтера и смолы"
            }
            Self::Exposure => "Выдержка слоя, с",
            Self::ExposureHint => "Время экспозиции обычного слоя: больше 0 и до 600 с",
            Self::BottomLayers => "Нижние слои, шт.",
            Self::BottomLayersHint => "Число слоёв с увеличенной выдержкой: от 0 до 1000",
            Self::BottomExposure => "Выдержка нижних слоёв, с",
            Self::BottomExposureHint => {
                "Время экспозиции каждого нижнего слоя: больше 0 и до 600 с"
            }
            Self::TransitionLayers => "Переходные слои, шт.",
            Self::TransitionLayersHint => {
                "Плавно изменить выдержку от нижних слоёв к обычным: от 0 до 1000"
            }
            Self::LiftHeight => "Высота подъёма, мм",
            Self::LiftHeightHint => "Расстояние подъёма платформы после слоя: от 0 до 100 мм",
            Self::LiftSpeed => "Скорость подъёма, мм/мин",
            Self::LiftSpeedHint => "Скорость подъёма платформы: от 0 до 10000 мм/мин",
            Self::RetractSpeed => "Скорость ретракта, мм/мин",
            Self::RetractSpeedHint => "Скорость возврата платформы вниз: от 0 до 10000 мм/мин",
            Self::LightOffDelay => "Light-off delay, с",
            Self::LightOffDelayHint => "Пауза после ретракта перед засветкой: от 0 до 600 с",
            Self::AntiAliasLevel => "Анти-алиасинг, уровень",
            Self::AntiAliasLevelHint => {
                "Уровень градаций края слоя и параметр экспорта: от 1 до 16"
            }
            Self::BlurLevel => "Blur, уровень",
            Self::BlurLevelHint => {
                "Радиус размытия изображения слоя в пикселях: от 0 до 16; 0 — выключено"
            }
            Self::Export => "Экспорт",
            Self::ExportHint => "Сохранить нарезанные слои в родном формате выбранного принтера",
            Self::UnsupportedExportHint => {
                "Родной формат принтера пока не поддерживается writer-ом Lumislice"
            }
            Self::About => "О программе",
            Self::AboutHint => "Показать название и версию приложения",
            Self::Theme => "Маракуя",
            Self::LanguageHint => "Переключить язык интерфейса",
            Self::ResetView => "Сбросить вид",
            Self::ResetViewHint => "Вернуть исходный ракурс и масштаб",
            Self::ViewportHint => {
                "Клик — выбрать модель, перетаскивание — вращение, колесо — масштаб"
            }
            Self::Working => "Выполняется операция…",
            Self::ModelLoaded => "Модель добавлена на сцену",
            Self::HollowDone => "Полость и дренаж готовы",
            Self::SupportsDone => "Поддержки добавлены",
            Self::SliceDone => "Нарезка завершена",
            Self::ExportDone => "Файл сохранён",
            Self::OperationFailed => "Операция не выполнена",
            Self::Layers => "Слоёв",
            Self::Plate => "Платформа, мм",
            Self::ModelView => "3D-модель",
            Self::LayerPreview => "Предпросмотр слоёв",
            Self::LayerPreviewHint => {
                "Выберите слой слайдером или числовым полем; изображение декодируется по запросу"
            }
            Self::NoLayerPreview => "Сначала нарежьте модель, чтобы просмотреть слои",
            Self::LayerNumber => "Слой",
            Self::LayerImageInvalid => "Изображение выбранного слоя повреждено",
            Self::ShowOverhangs => "Подсветка нависаний",
            Self::ShowOverhangsHint => {
                "Показать нависающие грани оранжевым, а отсоединённые острова красным"
            }
            Self::OverhangAngle => "Порог нависания, °",
            Self::OverhangAngleHint => {
                "Грани с углом нависания больше порога подсвечиваются оранжевым; 45° — стандартный порог"
            }
            Self::DetectingOverhangs => "Анализ нависаний и островов…",
            Self::Overhangs => "Нависающие грани",
            Self::Islands => "Острова",
        }
    }

    fn en(self) -> &'static str {
        match self {
            Self::Ready => "Ready",
            Self::File => "File",
            Self::Edit => "Edit",
            Self::View => "View",
            Self::Help => "Help",
            Self::Language => "Interface language",
            Self::SaveProject => "Save project",
            Self::SaveProjectHint => "Save the scene and settings to a project file",
            Self::SaveProjectStub => "Project saving is not implemented yet",
            Self::Exit => "Exit",
            Self::Move => "Move",
            Self::Rotate => "Rotate",
            Self::ModelScene => "Model / Scene",
            Self::SliceExport => "Slice / Export",
            Self::Overflow => "More tools",
            Self::OverflowHint => "Tools that do not fit on the toolbar",
            Self::OpenModel => "Add model",
            Self::OpenModelHint => "Load an STL, 3MF, or OBJ model onto the scene",
            Self::Printer => "Printer",
            Self::PrinterHint => "Choose a printer from the built-in database",
            Self::Vendor => "Vendor",
            Self::VendorHint => "Show models from one vendor",
            Self::AllVendors => "All vendors",
            Self::Model => "Model",
            Self::Models => "Scene models",
            Self::ModelListHint => {
                "Select the active model; clicking an object in 3D does the same"
            }
            Self::NoModel => "No models on the scene",
            Self::Triangles => "Triangles",
            Self::Dimensions => "Dimensions, mm",
            Self::Transform => "Active model transforms",
            Self::Position => "Position, mm",
            Self::PositionHint => "Position of the model's base center on the X/Y/Z axes",
            Self::Rotation => "Rotation, °",
            Self::RotationHint => "Rotate around the base center in X, then Y, then Z order",
            Self::Scale => "Scale, %",
            Self::ScaleHint => "Scale along each axis; 100% is the original size",
            Self::MoveHint => "Move the active model by 1 mm along this axis",
            Self::ResetRotation => "Reset rotation",
            Self::ResetRotationHint => "Restore 0° rotation on every axis",
            Self::ResetScale => "Original scale",
            Self::ResetScaleHint => "Restore 100% scale on every axis",
            Self::ScaleDownHint => "Shrink the model by 10% on every axis",
            Self::ScaleUpHint => "Enlarge the model by 10% on every axis",
            Self::DropOnPlate => "Drop on plate",
            Self::DropOnPlateHint => "Lower the active model so its lowest point is at Z=0",
            Self::AutoArrange => "Auto-arrange",
            Self::AutoArrangeHint => {
                "Arrange every model in rows without overlap and with a 2 mm gap"
            }
            Self::Duplicate => "Duplicate",
            Self::DuplicateHint => "Create an independent copy of the active model",
            Self::Delete => "Delete",
            Self::DeleteHint => "Remove the active model from the scene; this can be undone",
            Self::Undo => "Undo",
            Self::UndoHint => "Undo the last scene edit (Ctrl+Z)",
            Self::Redo => "Redo",
            Self::RedoHint => "Redo the undone scene edit (Ctrl+Shift+Z or Ctrl+Y)",
            Self::SliceScope => "Slice",
            Self::SliceScopeHint => "Slice only the active model or every model on the scene",
            Self::ActiveModel => "Active model",
            Self::AllModels => "All models",
            Self::WallThickness => "Wall, mm",
            Self::WallThicknessHint => "Wall thickness for the hollow model",
            Self::Drain => "Drain holes",
            Self::DrainHint => "Open every cavity at its lowest point",
            Self::Hollow => "Hollow",
            Self::HollowHint => "Create a cavity and add drainage when selected",
            Self::Supports => "Supports",
            Self::SupportsHint => "Add supports with the selected profile to the active model",
            Self::SupportLevel => "Profile",
            Self::SupportLevelHint => "Choose contact and pillar thickness",
            Self::Light => "Light",
            Self::Medium => "Medium",
            Self::Heavy => "Heavy",
            Self::Slice => "Slice",
            Self::SliceHint => "Build layers at the selected models' current world positions",
            Self::LayerHeight => "Layer height, mm",
            Self::LayerHeightHint => "Height of one printed layer: 0.01 to 0.3 mm",
            Self::PrintSettings => "Print settings",
            Self::ProjectProfileHint => {
                "Edits stay in the project profile and apply to the next slicing run"
            }
            Self::Resin => "Resin / profile",
            Self::ResinHint => {
                "Load exposure, motion, and material values from the selected resin profile"
            }
            Self::PrinterProfile => "Printer profile",
            Self::ResetPrintSettings => "Reset settings",
            Self::ResetPrintSettingsHint => {
                "Reload values from the selected printer and resin profiles"
            }
            Self::Exposure => "Layer exposure, s",
            Self::ExposureHint => "Normal layer exposure time: greater than 0 and up to 600 s",
            Self::BottomLayers => "Bottom layers",
            Self::BottomLayersHint => "Number of layers with longer exposure: 0 to 1000",
            Self::BottomExposure => "Bottom exposure, s",
            Self::BottomExposureHint => {
                "Exposure time for each bottom layer: greater than 0 and up to 600 s"
            }
            Self::TransitionLayers => "Transition layers",
            Self::TransitionLayersHint => {
                "Gradually change exposure from bottom to normal layers: 0 to 1000"
            }
            Self::LiftHeight => "Lift height, mm",
            Self::LiftHeightHint => "Platform lift distance after a layer: 0 to 100 mm",
            Self::LiftSpeed => "Lift speed, mm/min",
            Self::LiftSpeedHint => "Platform upward speed: 0 to 10000 mm/min",
            Self::RetractSpeed => "Retract speed, mm/min",
            Self::RetractSpeedHint => "Platform downward return speed: 0 to 10000 mm/min",
            Self::LightOffDelay => "Light-off delay, s",
            Self::LightOffDelayHint => "Pause after retract and before exposure: 0 to 600 s",
            Self::AntiAliasLevel => "Anti-alias level",
            Self::AntiAliasLevelHint => "Layer edge grayscale and export level: 1 to 16",
            Self::BlurLevel => "Blur level",
            Self::BlurLevelHint => "Layer image blur radius in pixels: 0 to 16; 0 disables blur",
            Self::Export => "Export",
            Self::ExportHint => "Save sliced layers in the selected printer's native format",
            Self::UnsupportedExportHint => {
                "Lumislice does not have a writer for this printer's native format yet"
            }
            Self::About => "About",
            Self::AboutHint => "Show the application name and version",
            Self::Theme => "Passion Fruit",
            Self::LanguageHint => "Switch the interface language",
            Self::ResetView => "Reset view",
            Self::ResetViewHint => "Restore the default camera angle and zoom",
            Self::ViewportHint => "Click to select a model, drag to orbit, scroll to zoom",
            Self::Working => "Operation in progress…",
            Self::ModelLoaded => "Model added to the scene",
            Self::HollowDone => "Hollowing and drainage complete",
            Self::SupportsDone => "Supports added",
            Self::SliceDone => "Slicing complete",
            Self::ExportDone => "File saved",
            Self::OperationFailed => "Operation failed",
            Self::Layers => "Layers",
            Self::Plate => "Build plate, mm",
            Self::ModelView => "3D model",
            Self::LayerPreview => "Layer preview",
            Self::LayerPreviewHint => {
                "Choose a layer with the slider or number field; its image is decoded on demand"
            }
            Self::NoLayerPreview => "Slice a model first to preview its layers",
            Self::LayerNumber => "Layer",
            Self::LayerImageInvalid => "The selected layer image is invalid",
            Self::ShowOverhangs => "Overhang highlighting",
            Self::ShowOverhangsHint => {
                "Show overhanging faces in orange and disconnected islands in red"
            }
            Self::OverhangAngle => "Overhang threshold, °",
            Self::OverhangAngleHint => {
                "Faces overhanging more than this angle turn orange; 45° is the standard threshold"
            }
            Self::DetectingOverhangs => "Detecting overhangs and islands…",
            Self::Overhangs => "Overhanging faces",
            Self::Islands => "Island faces",
        }
    }
}
