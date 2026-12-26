//! PyO3 extension (`satya_py._maps`) for continuous metric tactical maps, LoS/cover,
//! ballistics, and 2D texture/prop/token sprite catalogs.

pub mod tactical_map_py;

use pyo3::prelude::*;
use satya_py_bridge::define_wire_enum_registry;

define_wire_enum_registry! {
    coded: [
        ("BarrierPenetrationVerdict", satya_maps::barrier_ballistics::BarrierPenetrationVerdict),
        ("MapHoverCategory", satya_maps::tactical_map_inspect::MapHoverCategory),
        ("NarrativeZoneCategory", satya_maps::map_dressing::NarrativeZoneCategory),
        ("NarrativeZoneKind", satya_maps::map_dressing::NarrativeZoneKind),
        ("SectorPreset", satya_maps::tactical_map::SectorPreset),
        ("SpatialSensoryChannel", satya_maps::map_narrative_manifest::SpatialSensoryChannel),
    ],
    custom: [
        ("NonSolidPropKind", tactical_map_py::non_solid_prop_kind_codes),
    ]
}

/// PyO3 native extension module (`satya_py._maps`).
#[pymodule(name = "_maps")]
pub fn _maps(m: &Bound<'_, PyModule>) -> PyResult<()> {
    tactical_map_py::register_tactical_map_functions(m)?;
    m.add_function(wrap_pyfunction!(list_wire_enum_codes, m)?)?;
    m.add_function(wrap_pyfunction!(list_wire_enum_names, m)?)?;
    Ok(())
}
