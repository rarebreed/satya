# Tab 3: 3D Model Viewer & glTF (`.glb`) Export/Import (`#notebook-pane-model`)

The **3D Model** tab provides a rotatable **WebGPU glTF 2.0 (`.glb`) turntable** for inspecting operator miniature rigs, testing armor tints and shader modes, and exporting or importing custom `.glb` meshes for Blender and the Tactical Map.

![3D Model Tab — WebGPU glTF 2.0 Turntable](../../assets/manuals/11_tab_3d_model.png)

---

## 1. Selecting or Importing a 3D Asset

- **3D Asset (`#model-preset-select`)**:
  - `Valkyrie Exo-Rig (Sara)` (`valkyrie_rig`)
  - `Recon Suit Mk-IV (Marcus)` (`recon_mk4`)
  - `SecOps Heavy Sentry` (`secops_sentry`)
  - `Light Tactical Operative` (`operative_light`)
  - `Sector 4 Orbital Airlock` (`sector4_airlock`)
  - `Custom Imported (.glb)` (`custom_glb`)
- **Load `.glb` (`#model-glb-file-input`)**: Import any spec-compliant glTF 2.0 binary (`.glb`) file from your computer to preview it on the turntable—and select `Custom .glb` under **Figure** on the [Maps tab](./01-maps.md) to place it on the battlemap.
- **Download `.glb` (`#btn-export-glb-model`)**: Exports the currently viewed asset as a standard `.glb` file ready to open and customize in Blender.

---

## 2. Shader Modes, Lighting & Armor Tint

| Control | Options |
| :--- | :--- |
| **Shader Mode (`#model-render-mode`)** | `Wireframe + PBR`, `Clean PBR Armor`, `Cel-Shaded (Style C)`, `Cel-Shaded (Graphic Novel Ink)`, `Anatomical Hit Zones` (visualizes Satya's 13 anatomical hit zones), and `Thermal / IR Sensor`. |
| **Lighting (`#model-lighting-mode`)** | `Studio Matte`, `Outdoor Daylight`, `Dramatic Rim`, `Warm Sunset`, and `Noir Moonlight`. |
| **Armor Tint (`#model-tint-color`)** | Live color picker re-tinting armor surfaces. |
| **Reset View (`#btn-reset-model-camera`)** | Resets turntable camera orbit and zoom. |

Status pills (`#model-telemetry-pill`, `#model-wgpu-status-pill`) display triangle counts and active WebGPU stage status.
