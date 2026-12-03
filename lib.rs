//! Modelo del proyecto de IEEStudio y su cálculo completo.
//!
//! Una instalación se captura una sola vez en [`Project`]; de ese modelo
//! [`calculate`] deriva cada circuito, cada alimentador y el cuadro de cargas.

pub mod areas;
pub mod balance;
mod calc;
pub mod connection;
mod demand;
pub mod evaluation;
pub mod example;
pub mod fault;
mod model;
mod motors;
pub mod positions;
mod procedure;
pub mod quick;
pub mod review;
mod transformer;
pub mod verdict;

pub use calc::{
    calculate, Check, ConduitChoice, ElectrodeConductor, PanelResult, ProjectResult, Run,
    RunResult, Status, TransformerResult, MISSING_NONLINEAR,
};
pub use demand::DemandLine;
pub use model::{
    Area, Board, BreakerData, CatalogItem, Circuit, CompressorLoad, Connection, Demand,
    EmbeddedImage, FaultLocation, Feeder, ImageFormat, Load, LoadKind, MinimumLighting, MotorLoad,
    Mounting, Overrides, Panel, Phase, Pieces, Project, ProjectInfo, ReportImage, ServiceConductor,
    Settings, SheetSize, Source, SourceFault, Substation, Transformer, FORMAT_VERSION,
    MAX_IMAGE_BYTES,
};
pub use motors::{hp_label, ON_SITE};
pub use procedure::{insulation_name, material_name, plain, size_label, Step};
