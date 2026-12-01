use aladyn_engine::*;

#[test]
fn material_preset_contracts_validate_default_presets_and_reject_invalid_sensor_values() {
    for preset in get_default_brush_presets() {
        preset
            .validate_material_parameters()
            .unwrap_or_else(|error| panic!("{}: {error}", preset.id));
    }

    let mut preset = get_default_brush_presets()
        .into_iter()
        .find(|preset| preset.id == "watercolor-wash")
        .expect("watercolor preset exists");
    preset.watercolor_params.as_mut().unwrap().pigment_bleed = -0.01;
    assert!(preset.validate_material_parameters().is_err());

    let mut preset = get_default_brush_presets()
        .into_iter()
        .find(|preset| preset.id == "flat-oil-impasto")
        .expect("oil preset exists");
    preset.oil_params.as_mut().unwrap().viscosity = f64::NAN;
    assert!(preset.validate_material_parameters().is_err());

    let mut preset = get_default_brush_presets()
        .into_iter()
        .find(|preset| preset.id == "smudge-blender")
        .expect("smudge preset exists");
    preset.smudge_params.as_mut().unwrap().mix_ratio = 1.01;
    assert!(preset.validate_material_parameters().is_err());

    let mut preset = get_default_brush_presets()
        .into_iter()
        .find(|preset| preset.id == "pyramid-blur")
        .expect("blur preset exists");
    preset.blur_params.as_mut().unwrap().blur_radius = 5.01;
    assert!(preset.validate_material_parameters().is_err());

    let mut preset = get_default_brush_presets()
        .into_iter()
        .next()
        .expect("at least one brush preset");
    preset.texture_strength = -0.01;
    assert!(preset.validate_material_parameters().is_err());
}

#[test]
fn test_law_10_deterministic_noise() {
    let n1 = deterministic_noise_2d(42, 99, 1337);
    let n2 = deterministic_noise_2d(42, 99, 1337);
    assert_eq!(n1, n2);
    assert!(n1 >= 0.0 && n1 <= 1.0);
}

#[test]
fn test_cow_buffer_ensure_unique() {
    let mut buf1 = CowBuffer::new(16);
    buf1.ensure_unique()[0] = 123;
    assert_eq!(buf1.ref_count(), 1);

    let mut buf2 = buf1.clone_cow();
    assert_eq!(buf1.ref_count(), 2);
    assert_eq!(buf2.ref_count(), 2);
    assert_eq!(buf2.view()[0], 123);

    buf2.ensure_unique()[0] = 77;
    assert_eq!(buf1.view()[0], 123);
    assert_eq!(buf2.view()[0], 77);
    assert_eq!(buf1.ref_count(), 1);
    assert_eq!(buf2.ref_count(), 1);
}

#[test]
fn test_color_engine_lut_accuracy() {
    let mut max_err = 0;
    for i in 0..=255u8 {
        let lin = ColorEngine::srgb8_to_linear(i);
        let back = ColorEngine::linear_to_srgb8(lin);
        let err = (back as i32 - i as i32).abs();
        if err > max_err {
            max_err = err;
        }
    }
    assert!(
        max_err <= 1,
        "Expected max LUT roundtrip error <= 1, got {}",
        max_err
    );

    let rgb = ColorRGBA::new(210, 80, 60, 255);
    let hsv = ColorEngine::rgb_to_hsv(rgb);
    let rgb_back = ColorEngine::hsv_to_rgb(hsv, 255);
    assert!((rgb_back.r as i32 - rgb.r as i32).abs() <= 3);
}

#[test]
fn test_invertible_affine_viewport() {
    let viewport = ViewportTransform {
        pan_x: 35.0,
        pan_y: -45.0,
        zoom: 1.5,
        rotation_deg: 45.0,
        flip_x: true,
    };
    let doc_pt = Point2D::new(240.0, 610.0);
    let scr_pt =
        document_to_screen_point(doc_pt, 1024.0, 768.0, Point2D::new(640.0, 400.0), viewport);
    let roundtrip =
        screen_to_document_point(scr_pt, 1024.0, 768.0, Point2D::new(640.0, 400.0), viewport);
    let err = (roundtrip.x - doc_pt.x).hypot(roundtrip.y - doc_pt.y);
    assert!(
        err < 1e-6,
        "Expected affine roundtrip error < 1e-6, got {}",
        err
    );
}

#[test]
fn test_symmetry_grain_determinism() {
    let quad_pts = compute_symmetry_points(
        Point2D::new(100.0, 200.0),
        1000.0,
        800.0,
        SymmetryMode::Quad,
    );
    assert_eq!(quad_pts.len(), 4);
    assert_eq!(quad_pts[1], Point2D::new(900.0, 200.0));

    let grain = TextureEngine::sample_paper_grain(55.0, 88.0, "cold-press", 0.8);
    assert!(grain > 0.1 && grain <= 1.0);
}

#[test]
fn test_bezier_lut_curve() {
    let curve = BezierLutCurve::new(Point2D::new(0.33, 0.33), Point2D::new(0.66, 0.66), true);
    assert_eq!(curve.sample(0.0), 0.0);
    assert_eq!(curve.sample(1.0), 1.0);
    let mid = curve.sample(0.5);
    assert!((mid - 0.5).abs() < 0.05);
}

#[test]
fn test_bezier_lut_curve_rehydrates_cache_and_preserves_inversion() {
    let curve = BezierLutCurve::new_with_inverted(
        Point2D::new(0.33, 0.33),
        Point2D::new(0.66, 0.66),
        true,
        true,
    );
    assert!((curve.sample(0.2) - 0.8).abs() < 1e-6);
    assert!((curve.sample(0.75) - 0.25).abs() < 1e-6);

    let encoded =
        serde_json::to_value(&curve).expect("curve controls and inversion state must serialize");
    assert!(
        encoded.get("lut").is_none(),
        "runtime LUT must not cross the bridge"
    );
    let decoded: BezierLutCurve = serde_json::from_value(encoded)
        .expect("curve deserialization must rebuild its runtime LUT");
    assert!(decoded.inverted);
    assert!((decoded.sample(0.2) - 0.8).abs() < 1e-6);
    assert!((decoded.sample(0.75) - 0.25).abs() < 1e-6);
    assert!(decoded.lut().iter().any(|value| *value > 0.2));

    let legacy: BezierLutCurve = serde_json::from_value(serde_json::json!({
        "p1": { "x": 0.33, "y": 0.33 },
        "p2": { "x": 0.66, "y": 0.66 },
        "enabled": true
    }))
    .expect("legacy curves without inverted field must remain valid");
    assert!(!legacy.inverted);
    assert!((legacy.sample(0.2) - 0.2).abs() < 1e-6);
}

#[test]
fn test_velocity_size_sensor_combines_with_pressure_and_uses_minimum() {
    let mut preset = BrushPreset::default();
    preset.pressure_size = false;
    preset.velocity_size_curve = Some(BezierLutCurve::new(
        Point2D::new(0.33, 0.33),
        Point2D::new(0.66, 0.66),
        true,
    ));
    preset.min_velocity_size_ratio = 0.2;
    assert!((BrushEngine::calculate_size_factor(1.0, Some(0.4), &preset) - 0.2).abs() < 1e-6);
    assert!((BrushEngine::calculate_size_factor(1.0, Some(2.6), &preset) - 1.0).abs() < 1e-6);

    preset.velocity_size_curve = Some(BezierLutCurve::new_with_inverted(
        Point2D::new(0.33, 0.33),
        Point2D::new(0.66, 0.66),
        true,
        true,
    ));
    assert!((BrushEngine::calculate_size_factor(1.0, Some(0.4), &preset) - 1.0).abs() < 1e-6);
    assert!((BrushEngine::calculate_size_factor(1.0, Some(2.6), &preset) - 0.2).abs() < 1e-6);

    preset.pressure_size = true;
    preset.min_size_ratio = 0.5;
    preset.velocity_size_curve = Some(BezierLutCurve::new(
        Point2D::new(0.33, 0.33),
        Point2D::new(0.66, 0.66),
        true,
    ));
    assert!((BrushEngine::calculate_size_factor(0.0, Some(0.4), &preset) - 0.1).abs() < 1e-6);
    assert!((BrushEngine::calculate_size_factor(0.0, None, &preset) - 0.5).abs() < 1e-6);
}

#[test]
fn test_centripetal_spline_c1() {
    let p0 = Point2D::new(0.0, 0.0);
    let p1 = Point2D::new(10.0, 0.0);
    let p2 = Point2D::new(20.0, 10.0);
    let p3 = Point2D::new(30.0, 10.0);

    let start = evaluate_centripetal_spline(p0, p1, p2, p3, 0.0);
    let end = evaluate_centripetal_spline(p0, p1, p2, p3, 1.0);
    assert!((start.x - p1.x).abs() < 1e-3);
    assert!((start.y - p1.y).abs() < 1e-3);
    assert!((end.x - p2.x).abs() < 1e-3);
    assert!((end.y - p2.y).abs() < 1e-3);
}

#[test]
fn test_sparse_tile_grid_law_12() {
    assert_eq!(TILE_SIZE, 128);
    assert_eq!(TILE_BYTE_SIZE_RGBA8, 65536);

    let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
    assert_eq!(grid.active_tile_count(), 0);
    assert_eq!(grid.allocated_bytes(), 0);

    // Transparent pixel does not allocate
    grid.write_pixel(300.0, 300.0, ColorRGBA::new(255, 0, 0, 0));
    assert_eq!(grid.active_tile_count(), 0);

    // Opaque pixel allocates 1 tile
    grid.write_pixel(300.0, 300.0, ColorRGBA::new(240, 100, 50, 255));
    assert_eq!(grid.active_tile_count(), 1);
    assert_eq!(grid.allocated_bytes(), 65536);

    let px = grid.read_pixel(300.0, 300.0);
    assert_eq!(px, ColorRGBA::new(240, 100, 50, 255));
}

#[test]
fn test_selection_mask() {
    let mut sel = SelectionMask::new();
    sel.set_rect_selection(Some(Rect::new(20.0, 20.0, 40.0, 40.0)), 256.0, 256.0);
    assert!(sel.is_selected(30.0, 30.0));
    assert!(!sel.is_selected(10.0, 10.0));

    sel.invert();
    assert!(!sel.is_selected(30.0, 30.0));
    assert!(sel.is_selected(10.0, 10.0));
}

#[test]
fn test_stroke_engine_stabilizer() {
    let mut st = StrokeEngine::create_state();
    let s0 = StrokeEngine::stabilize_sample(
        &mut st,
        PointerSample {
            x: 10.0,
            y: 10.0,
            pressure: 0.5,
            tilt_x: 0.0,
            tilt_y: 0.0,
            timestamp_ms: 0.0,
        },
        0.5,
    );
    let s1 = StrokeEngine::stabilize_sample(
        &mut st,
        PointerSample {
            x: 50.0,
            y: 10.0,
            pressure: 0.8,
            tilt_x: 0.0,
            tilt_y: 0.0,
            timestamp_ms: 80.0,
        },
        0.5,
    );
    let (samples, _) = StrokeEngine::emit_spaced_samples(&mut st, Some(s0), s1, 4.0, false);
    assert!(samples.len() >= 3);
}

#[test]
fn test_layer_stack_and_blend_modes() {
    let mut stack = LayerStackEngine::new();
    let (valid, reason) = stack.validate_integrity();
    assert!(valid, "Integrity check failed: {:?}", reason);
    assert_eq!(stack.layers().len(), 1);

    let new_uid = stack.duplicate_layer(stack.active_layer_uid());
    assert!(new_uid.is_some());
    assert_eq!(stack.layers().len(), 2);

    // Test blend mode arithmetic
    let mult = LayerStackEngine::blend_channel(BlendMode::Multiply, 0.5, 0.5);
    assert!((mult - 0.25).abs() < 1e-4);

    let screen = LayerStackEngine::blend_channel(BlendMode::Screen, 0.5, 0.5);
    assert!((screen - 0.75).abs() < 1e-4);

    // Test non-separable luminosity blend
    let (lr, lg, lb) = LayerStackEngine::blend_luminosity_rgb(0.8, 0.2, 0.1, 0.1, 0.9, 0.2);
    assert!(lr >= 0.0 && lr <= 1.0);
    assert!(lg >= 0.0 && lg <= 1.0);
    assert!(lb >= 0.0 && lb <= 1.0);
}

#[test]
fn test_history_cow_undo_redo() {
    let mut history = HistoryEngine::new(10);
    let mut stack = LayerStackEngine::new();

    let snap0 = stack.clone_stack_cow();
    stack.add_layer(Some("Extra Layer".to_string()), None);
    assert_eq!(stack.layers().len(), 2);

    let snap1 = stack.clone_stack_cow();
    history.push_snapshot("Added layer".to_string(), snap0);

    assert!(history.can_undo());
    assert!(!history.can_redo());

    let entry = history.undo(snap1).expect("Undo should succeed");
    stack.restore_stack_cow(entry.snapshot);
    assert_eq!(stack.layers().len(), 1);
    assert!(history.can_redo());

    let redo_entry = history
        .redo(stack.clone_stack_cow())
        .expect("Redo should succeed");
    stack.restore_stack_cow(redo_entry.snapshot);
    assert_eq!(stack.layers().len(), 2);
}

#[test]
fn test_io_lumen_roundtrip() {
    let mut stack = LayerStackEngine::new();
    let layer = stack.get_active_layer_mut();
    layer
        .grid
        .write_pixel(10.0, 10.0, ColorRGBA::new(255, 128, 64, 255));

    let json = IoEngine::serialize_document(
        Some("Test Artwork".to_string()),
        Some(300.0),
        1024,
        768,
        PixelFormat::RGBA8,
        ColorSpaceMode::LinearLight,
        ICCProfileId::SrgbIec61966,
        stack.paper_color(),
        stack.paper_visible(),
        Some(stack.paper_texture_id().to_string()),
        Some(stack.paper_texture_strength()),
        stack.active_layer_uid(),
        stack.layers(),
    )
    .expect("Serialization failed");

    assert!(json.contains("LUMENIA_OPEN_DOCUMENT"));
    assert!(json.contains("Test Artwork"));

    let loaded = IoEngine::deserialize_document(&json).expect("Deserialization failed");
    assert_eq!(loaded.document_name, "Test Artwork");
    assert_eq!(loaded.width, 1024);
    assert_eq!(loaded.height, 768);
    assert_eq!(loaded.layers.len(), 1);

    let active_loaded = loaded
        .layers
        .iter()
        .find(|l| l.uid == loaded.active_layer_uid)
        .unwrap();
    let pixel = active_loaded.grid.read_pixel(10.0, 10.0);
    assert_eq!(pixel, ColorRGBA::new(255, 128, 64, 255));
}

#[test]
fn test_smudge_facade_keeps_one_material_session_across_pointer_samples() {
    let mut facade = AladynPaintingEngineFacade::new(128, 128, false, true);
    facade.set_active_preset_id("smudge-blender".to_string());
    assert!(facade.update_active_preset_json(
        r#"{
            "sizePx": 36.0,
            "opacity": 1.0,
            "flow": 1.0,
            "stabilizer": 0.0,
            "stabilizerEnabled": false,
            "spacingRatio": 0.08,
            "smudgeParams": {
                "mixRatio": 0.9,
                "colorPickup": 0.0,
                "smudgeStretch": 1.0
            }
        }"#,
    ));

    {
        let layer = facade.context_mut().layer_stack.get_active_layer_mut();
        for y in 0..128 {
            for x in 0..128 {
                layer
                    .grid
                    .write_pixel(x as f64, y as f64, ColorRGBA::new(255, 255, 255, 255));
            }
        }
        for y in 48..81 {
            for x in 63..66 {
                layer
                    .grid
                    .write_pixel(x as f64, y as f64, ColorRGBA::new(0, 0, 0, 255));
            }
        }
    }

    facade.begin_stroke(PointerSample {
        x: 64.0,
        y: 64.0,
        pressure: 1.0,
        tilt_x: 0.0,
        tilt_y: 0.0,
        timestamp_ms: 1000.0,
    });
    let first_session = facade.context().active_stroke.as_ref().unwrap();
    assert_eq!(first_session.material_sessions.len(), 1);
    assert!(first_session.material_sessions[0].is_started());
    let first_dab_count = first_session.dabs_count;

    for (index, x) in [72.0, 80.0, 88.0, 96.0].into_iter().enumerate() {
        facade.move_stroke(
            PointerSample {
                x,
                y: 64.0,
                pressure: 1.0,
                tilt_x: 0.0,
                tilt_y: 0.0,
                timestamp_ms: 1016.0 + index as f64 * 16.0,
            },
            false,
        );
    }

    let active_session = facade.context().active_stroke.as_ref().unwrap();
    assert_eq!(active_session.material_sessions.len(), 1);
    assert!(active_session.material_sessions[0].is_started());
    assert!(
        active_session.dabs_count > first_dab_count,
        "movement must be rendered through the same material session",
    );

    facade.end_stroke();
    assert!(facade.context().active_stroke.is_none());
    let active_layer = facade.context().layer_stack.get_active_layer();
    assert!(
        active_layer.grid.read_pixel(96.0, 64.0).r < 220,
        "the moved stroke must commit carried pigment to the active layer",
    );
}

#[test]
fn test_engine_facade_stroke_lifecycle() {
    let mut facade = AladynPaintingEngineFacade::new(512, 512, false, true);
    assert!(facade.context().has_open_document);
    assert_eq!(facade.get_layers_metadata().len(), 1);

    // Stroke lifecycle
    facade.begin_stroke(PointerSample {
        x: 100.0,
        y: 100.0,
        pressure: 0.8,
        tilt_x: 0.0,
        tilt_y: 0.0,
        timestamp_ms: 1000.0,
    });
    assert!(facade.context().active_stroke.is_some());

    facade.move_stroke(
        PointerSample {
            x: 120.0,
            y: 120.0,
            pressure: 0.9,
            tilt_x: 0.0,
            tilt_y: 0.0,
            timestamp_ms: 1016.0,
        },
        false,
    );

    facade.end_stroke();
    assert!(facade.context().active_stroke.is_none());
    assert!(facade.context().history.can_undo());

    // Check that composited buffer has content
    let buf_len = facade.composited_buffer_len();
    assert_eq!(buf_len, 512 * 512 * 4);

    let active_tiles = facade.get_all_active_tiles();
    assert!(!active_tiles.is_empty());
}

#[test]
fn test_module_1_hierarchical_layer_tree_and_cycles() {
    let mut stack = LayerStackEngine::new();
    let _initial_count = stack.layers().len();

    // 1. Create a group
    let group = stack.add_group(Some("Folder A".to_string()), None);
    let g_uid = group.uid;
    assert!(group.is_group());
    assert_eq!(group.blend_mode, BlendMode::PassThrough);
    assert_eq!(group.node_type, LayerNodeType::Group);

    // 2. Add child layers inside group
    let child1 = stack.add_layer(Some("Child 1".to_string()), None);
    let c1_uid = child1.uid;
    assert!(stack.set_layer_parent(c1_uid, Some(g_uid)));

    let child2 = stack.add_layer(Some("Child 2".to_string()), None);
    let c2_uid = child2.uid;
    assert!(stack.set_layer_parent(c2_uid, Some(g_uid)));

    let (valid, err) = stack.validate_integrity();
    assert!(valid, "Stack should be valid: {:?}", err);

    // 3. Test cycle guard: cannot set group parent to itself
    assert!(!stack.set_layer_parent(g_uid, Some(g_uid)));

    // 4. Test cycle guard: cannot set parent to child (G -> C1, then C1 -> G)
    let sub_group = stack.add_group(Some("Sub Folder".to_string()), Some(g_uid));
    let sg_uid = sub_group.uid;
    assert!(!stack.set_layer_parent(g_uid, Some(sg_uid))); // cycle prevented!

    let (valid_after, _) = stack.validate_integrity();
    assert!(valid_after);
}

#[test]
fn test_module_1_effective_opacity_and_visibility() {
    let mut stack = LayerStackEngine::new();
    let group = stack.add_group(Some("Effects Folder".to_string()), None);
    let g_uid = group.uid;

    let child = stack.add_layer(Some("Glow".to_string()), None);
    let c_uid = child.uid;
    stack.set_layer_parent(c_uid, Some(g_uid));

    // Initial: both 100% opacity
    assert_eq!(stack.get_effective_opacity(c_uid), 1.0);
    assert!(stack.is_effectively_visible(c_uid));

    // Group 50%, child 60% -> 30%
    stack.get_layer_by_uid_mut(g_uid).unwrap().opacity = 0.5;
    stack.get_layer_by_uid_mut(c_uid).unwrap().opacity = 0.6;
    let eff = stack.get_effective_opacity(c_uid);
    assert!((eff - 0.30).abs() < 1e-4);

    // Hide group -> effective opacity becomes 0.0 and visibility false
    stack.get_layer_by_uid_mut(g_uid).unwrap().visible = false;
    assert_eq!(stack.get_effective_opacity(c_uid), 0.0);
    assert!(!stack.is_effectively_visible(c_uid));

    // Re-enable group -> restores 30%
    stack.get_layer_by_uid_mut(g_uid).unwrap().visible = true;
    assert!((stack.get_effective_opacity(c_uid) - 0.30).abs() < 1e-4);
    assert!(stack.is_effectively_visible(c_uid));
}

#[test]
fn test_module_1_group_duplication_and_deletion() {
    let mut stack = LayerStackEngine::new();
    let g = stack.add_group(Some("Folder".to_string()), None);
    let g_uid = g.uid;

    let c = stack.add_layer(Some("Item".to_string()), None);
    let c_uid = c.uid;
    stack.set_layer_parent(c_uid, Some(g_uid));

    let count_before = stack.layers().len();
    let dup_uid = stack
        .duplicate_layer(g_uid)
        .expect("Duplicate group should succeed");
    assert_eq!(stack.layers().len(), count_before + 2); // Group copy + Item copy

    let dup_group = stack.get_layer_by_uid(dup_uid).unwrap();
    assert!(dup_group.is_group());
    assert_eq!(dup_group.name, "Folder Copy");

    // Deleting original group removes both group and its child
    assert!(stack.delete_layer(g_uid));
    assert!(stack.get_layer_by_uid(g_uid).is_none());
    assert!(stack.get_layer_by_uid(c_uid).is_none());
    // Duplicate remains intact
    assert!(stack.get_layer_by_uid(dup_uid).is_some());
}

#[test]
fn test_module_1_flatten_group_with_undo() {
    let mut history = HistoryEngine::new(5);
    let mut stack = LayerStackEngine::new();

    let g = stack.add_group(Some("To Flatten".to_string()), None);
    let g_uid = g.uid;

    let c1 = stack.add_layer(Some("Layer 1".to_string()), None);
    let c1_uid = c1.uid;
    c1.grid
        .write_pixel(50.0, 50.0, ColorRGBA::new(255, 0, 0, 255));
    stack.set_layer_parent(c1_uid, Some(g_uid));

    let c2 = stack.add_layer(Some("Layer 2".to_string()), None);
    let c2_uid = c2.uid;
    c2.grid
        .write_pixel(50.0, 50.0, ColorRGBA::new(0, 0, 255, 255));
    stack.set_layer_parent(c2_uid, Some(g_uid));

    // Save snapshot before flatten
    let pre_snap = stack.clone_stack_cow();
    history.push_snapshot("Before Flatten".to_string(), pre_snap);

    let (ok, dirty) = stack.flatten_group(g_uid, 512, 512, ColorSpaceMode::LinearLight);
    assert!(ok);
    assert!(dirty.is_some());

    // Group is now a Drawing layer and children are removed
    let flattened = stack.get_layer_by_uid(g_uid).unwrap();
    assert!(!flattened.is_group());
    assert_eq!(flattened.node_type, LayerNodeType::Drawing);
    assert!(stack.get_layer_by_uid(c1_uid).is_none());
    assert!(stack.get_layer_by_uid(c2_uid).is_none());

    // Undo restores the group and both children
    let post_snap = stack.clone_stack_cow();
    let restored_entry = history.undo(post_snap).expect("Undo should succeed");
    stack.restore_stack_cow(restored_entry.snapshot);

    let restored_g = stack.get_layer_by_uid(g_uid).unwrap();
    assert!(restored_g.is_group());
    assert!(stack.get_layer_by_uid(c1_uid).is_some());
    assert!(stack.get_layer_by_uid(c2_uid).is_some());
}

#[test]
fn test_recursive_layer_and_group_creation_when_folder_selected() {
    let mut stack = LayerStackEngine::new();
    assert_eq!(stack.layers().len(), 1);
    let root_layer_uid = stack.active_layer_uid();

    // 1. Add group at root -> active becomes group
    let grp1 = stack.add_group(Some("Folder 1".to_string()), None);
    let g1_uid = grp1.uid;
    assert_eq!(stack.active_layer_uid(), g1_uid);

    // 2. With Folder 1 selected, create new layer -> automatically child of Folder 1!
    let child1 = stack.add_layer(Some("Child 1 In Folder 1".to_string()), None);
    let c1_uid = child1.uid;
    assert_eq!(child1.parent_uid, Some(g1_uid));
    assert_eq!(stack.active_layer_uid(), c1_uid);

    // 3. With Child 1 selected (inside Folder 1), create another layer -> also child of Folder 1!
    let child2 = stack.add_layer(Some("Child 2 In Folder 1".to_string()), None);
    let c2_uid = child2.uid;
    assert_eq!(child2.parent_uid, Some(g1_uid));
    assert_eq!(stack.active_layer_uid(), c2_uid);

    // 4. Select Folder 1 again, create new folder -> automatically SUBGROUP inside Folder 1!
    stack.set_active_layer_uid(g1_uid);
    let subgrp = stack.add_group(Some("Subfolder A".to_string()), None);
    let sg_uid = subgrp.uid;
    assert_eq!(subgrp.parent_uid, Some(g1_uid));
    assert_eq!(stack.active_layer_uid(), sg_uid);

    // 5. With Subfolder A selected, create layer -> child of Subfolder A!
    let subchild = stack.add_layer(Some("Nested Item".to_string()), None);
    let sc_uid = subchild.uid;
    assert_eq!(subchild.parent_uid, Some(sg_uid));
    assert_eq!(stack.active_layer_uid(), sc_uid);

    // 6. Select root layer and create layer -> parent is None
    stack.set_active_layer_uid(root_layer_uid);
    let root2 = stack.add_layer(Some("Root Layer 2".to_string()), None);
    assert_eq!(root2.parent_uid, None);

    let (valid, err) = stack.validate_integrity();
    assert!(valid, "Hierarchy must remain cycle-free: {:?}", err);
}

#[test]
fn test_layer_reparent_rebuilds_compositor_stack_in_tree_order() {
    let mut stack = LayerStackEngine::new();
    let root_uid = stack.active_layer_uid();

    let group_uid = stack.add_group(Some("Group".to_string()), None).uid;
    let existing_child_uid = stack
        .add_layer(Some("Existing Child".to_string()), Some(group_uid))
        .uid;

    stack.set_active_layer_uid(root_uid);
    let reparented_uid = stack.add_layer(Some("Reparented".to_string()), None).uid;

    assert!(stack.set_layer_parent(reparented_uid, Some(group_uid)));

    let ordered: Vec<u32> = stack.layers().iter().map(|layer| layer.uid).collect();
    assert_eq!(
        ordered,
        vec![root_uid, group_uid, reparented_uid, existing_child_uid],
        "the native compositor order must match the visible depth-first layer tree"
    );
    assert_eq!(
        stack.get_layer_by_uid(reparented_uid).unwrap().parent_uid,
        Some(group_uid)
    );
    assert!(!stack.get_layer_by_uid(group_uid).unwrap().collapsed);
}

#[test]
fn test_layer_reorder_moves_complete_group_subtrees_within_siblings() {
    let mut stack = LayerStackEngine::new();
    let root_uid = stack.active_layer_uid();

    let group_a_uid = stack.add_group(Some("Group A".to_string()), None).uid;
    let child_a_uid = stack
        .add_layer(Some("Child A".to_string()), Some(group_a_uid))
        .uid;

    stack.set_active_layer_uid(root_uid);
    let root_sibling_uid = stack.add_layer(Some("Root Sibling".to_string()), None).uid;

    stack.set_active_layer_uid(root_sibling_uid);
    let group_b_uid = stack.add_group(Some("Group B".to_string()), None).uid;
    let child_b_uid = stack
        .add_layer(Some("Child B".to_string()), Some(group_b_uid))
        .uid;

    assert!(stack.reorder_layer(group_b_uid, true));
    let ordered_after_move: Vec<u32> = stack.layers().iter().map(|layer| layer.uid).collect();
    assert_eq!(
        ordered_after_move,
        vec![
            root_uid,
            root_sibling_uid,
            group_a_uid,
            child_a_uid,
            group_b_uid,
            child_b_uid,
        ],
        "moving a group must move its children as one contiguous subtree"
    );

    assert!(stack.reorder_layer(group_b_uid, false));
    let ordered_after_return: Vec<u32> = stack.layers().iter().map(|layer| layer.uid).collect();
    assert_eq!(
        ordered_after_return,
        vec![
            root_uid,
            root_sibling_uid,
            group_b_uid,
            child_b_uid,
            group_a_uid,
            child_a_uid,
        ]
    );

    assert!(
        !stack.reorder_layer(child_b_uid, false),
        "a child cannot be reordered across its group boundary"
    );
}

#[test]
fn test_group_duplication_keeps_original_and_duplicate_subtrees_contiguous() {
    let mut stack = LayerStackEngine::new();
    let root_uid = stack.active_layer_uid();
    let group_uid = stack.add_group(Some("Original".to_string()), None).uid;
    let child_uid = stack
        .add_layer(Some("Child".to_string()), Some(group_uid))
        .uid;
    let nested_group_uid = stack
        .add_group(Some("Nested".to_string()), Some(group_uid))
        .uid;
    let nested_child_uid = stack
        .add_layer(Some("Nested Child".to_string()), Some(nested_group_uid))
        .uid;

    let duplicate_group_uid = stack
        .duplicate_layer(group_uid)
        .expect("group duplication should succeed");
    let duplicate_layers: Vec<_> = stack
        .layers()
        .iter()
        .filter(|layer| layer.uid != root_uid)
        .collect();

    assert_eq!(
        duplicate_layers[0].uid, group_uid,
        "the original group must precede its descendants"
    );
    assert_eq!(duplicate_layers[1].uid, child_uid);
    assert_eq!(duplicate_layers[2].uid, nested_group_uid);
    assert_eq!(duplicate_layers[3].uid, nested_child_uid);
    assert_eq!(duplicate_layers[4].uid, duplicate_group_uid);
    assert_eq!(
        duplicate_layers[5].parent_uid,
        Some(duplicate_group_uid),
        "the copied direct child must belong to the copied group"
    );
    assert!(
        stack
            .layers()
            .iter()
            .position(|layer| layer.uid == nested_child_uid)
            .unwrap()
            < stack
                .layers()
                .iter()
                .position(|layer| layer.uid == duplicate_group_uid)
                .unwrap(),
        "the copied group must not be inserted before the original group contents"
    );
}

#[test]
fn test_merge_down_respects_parent_and_sibling_boundaries() {
    let mut stack = LayerStackEngine::new();
    let group_uid = stack.add_group(Some("Folder".to_string()), None).uid;
    let first_uid = stack
        .add_layer(Some("First".to_string()), Some(group_uid))
        .uid;

    let (merged_first, _) =
        stack.merge_layer_down(first_uid, 512, 512, ColorSpaceMode::LinearLight);
    assert!(
        !merged_first,
        "the first child must not merge into its parent group"
    );

    let second_uid = stack
        .add_layer(Some("Second".to_string()), Some(group_uid))
        .uid;
    let (merged_group, _) =
        stack.merge_layer_down(group_uid, 512, 512, ColorSpaceMode::LinearLight);
    assert!(
        !merged_group,
        "groups are flattened, not merged as raster siblings"
    );

    let (merged_second, _) =
        stack.merge_layer_down(second_uid, 512, 512, ColorSpaceMode::LinearLight);
    assert!(
        merged_second,
        "adjacent drawing siblings in one group may merge"
    );
    assert!(stack.get_layer_by_uid(first_uid).is_some());
    assert!(stack.get_layer_by_uid(second_uid).is_none());
    assert_eq!(
        stack.get_layer_by_uid(first_uid).unwrap().parent_uid,
        Some(group_uid)
    );
}

#[test]
fn test_brush_opacity_and_flow_are_zero_safe_and_not_double_applied() {
    let sample = PointerSample {
        x: 64.0,
        y: 64.0,
        pressure: 1.0,
        tilt_x: 0.0,
        tilt_y: 0.0,
        timestamp_ms: 1.0,
    };
    let color = ColorRGBA::new(40, 80, 120, 255);

    let mut standard = BrushPreset::default();
    standard.engine_type = EngineType::Standard;
    standard.opacity = 0.8;
    standard.flow = 0.25;
    standard.pressure_size = false;
    standard.pressure_opacity = false;
    standard.scatter_count = 1;

    let standard_dabs = BrushEngine::build_dabs_for_sample(
        &sample,
        0.0,
        &standard,
        color,
        128.0,
        128.0,
        SymmetryMode::None,
        None,
    );
    assert_eq!(standard_dabs.len(), 1);
    assert!(
        (standard_dabs[0].opacity - 0.8).abs() < 1e-12,
        "Standard opacity is the stroke ceiling; flow is applied once by StandardMaterial"
    );

    let mut inker = standard.clone();
    inker.engine_type = EngineType::Inker;
    let inker_dabs = BrushEngine::build_dabs_for_sample(
        &sample,
        0.0,
        &inker,
        color,
        128.0,
        128.0,
        SymmetryMode::None,
        None,
    );
    assert_eq!(inker_dabs.len(), 1);
    assert!(
        (inker_dabs[0].opacity - 0.2).abs() < 1e-12,
        "non-Standard materials receive the combined opacity and flow strength once"
    );

    let mut zero_opacity = standard.clone();
    zero_opacity.opacity = 0.0;
    assert!(BrushEngine::build_dabs_for_sample(
        &sample,
        0.0,
        &zero_opacity,
        color,
        128.0,
        128.0,
        SymmetryMode::None,
        None,
    )
    .is_empty());

    let mut zero_flow = standard.clone();
    zero_flow.flow = 0.0;
    assert!(BrushEngine::build_dabs_for_sample(
        &sample,
        0.0,
        &zero_flow,
        color,
        128.0,
        128.0,
        SymmetryMode::None,
        None,
    )
    .is_empty());
}

#[test]
fn test_brush_particle_scatter_is_bounded_and_deterministic() {
    let sample = PointerSample {
        x: 64.0,
        y: 64.0,
        pressure: 1.0,
        tilt_x: 0.0,
        tilt_y: 0.0,
        timestamp_ms: 1.0,
    };
    let color = ColorRGBA::new(40, 80, 120, 255);
    let mut preset = BrushPreset::default();
    preset.engine_type = EngineType::Standard;
    preset.pressure_size = false;
    preset.pressure_opacity = false;
    preset.scatter_count = 4;
    preset.scatter_radius = 1.0;

    let first = BrushEngine::build_dabs_for_sample(
        &sample,
        0.0,
        &preset,
        color,
        128.0,
        128.0,
        SymmetryMode::None,
        None,
    );
    let second = BrushEngine::build_dabs_for_sample(
        &sample,
        0.0,
        &preset,
        color,
        128.0,
        128.0,
        SymmetryMode::None,
        None,
    );
    assert_eq!(first.len(), 4);
    assert_eq!(first, second);
    assert!((first[0].x - 61.079559129677364).abs() < 1e-9);
    assert!((first[0].y - 58.825998140877346).abs() < 1e-9);
    assert!((first[0].radius - 2.4044706744320634).abs() < 1e-9);
    assert!(
        first
            .iter()
            .any(|dab| dab.x != sample.x || dab.y != sample.y),
        "scatter must move particles away from the central dab point"
    );

    let symmetric = BrushEngine::build_dabs_for_sample(
        &sample,
        0.0,
        &preset,
        color,
        128.0,
        128.0,
        SymmetryMode::Quad,
        None,
    );
    assert_eq!(symmetric.len(), 16);

    preset.scatter_count = 64;
    let capped = BrushEngine::build_dabs_for_sample(
        &sample,
        0.0,
        &preset,
        color,
        128.0,
        128.0,
        SymmetryMode::None,
        None,
    );
    assert_eq!(capped.len(), 16);
}

#[test]
fn test_pencil_tilt_contact_area_matches_native_reference_thresholds() {
    let sample = PointerSample {
        x: 64.0,
        y: 64.0,
        pressure: 1.0,
        tilt_x: 0.0,
        tilt_y: 0.0,
        timestamp_ms: 1.0,
    };
    let mut preset = BrushPreset::default();
    preset.engine_type = EngineType::Pencil;
    preset.size_px = 8.0;
    preset.roundness = 0.75;
    preset.angle_deg = 35.0;
    preset.pressure_size = false;
    preset.pressure_opacity = false;
    preset.pencil_params = Some(PencilParams {
        graphite_hardness: 0.5,
        tilt_shading_enabled: true,
    });

    let at_threshold = BrushEngine::build_dabs_for_sample(
        &PointerSample {
            tilt_x: 25.0,
            ..sample
        },
        0.0,
        &preset,
        ColorRGBA::new(40, 80, 120, 255),
        128.0,
        128.0,
        SymmetryMode::None,
        None,
    );
    assert_eq!(at_threshold.len(), 1);
    assert!((at_threshold[0].radius - 4.0).abs() < 1e-12);
    assert!((at_threshold[0].roundness - 0.75).abs() < 1e-12);

    let full_tilt = BrushEngine::build_dabs_for_sample(
        &PointerSample {
            tilt_x: 90.0,
            ..sample
        },
        0.0,
        &preset,
        ColorRGBA::new(40, 80, 120, 255),
        128.0,
        128.0,
        SymmetryMode::None,
        None,
    );
    assert_eq!(full_tilt.len(), 1);
    assert!((full_tilt[0].radius - 12.8).abs() < 1e-12);
    assert!((full_tilt[0].roundness - 0.3375).abs() < 1e-12);
    assert!((full_tilt[0].angle_rad - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
}

#[test]
fn test_brush_material_parameter_blocks_serialize_camel_case_for_ui_contract() {
    let mut preset = BrushPreset::default();
    preset.pencil_params = Some(PencilParams {
        graphite_hardness: 0.4,
        tilt_shading_enabled: true,
    });
    preset.marker_params = Some(MarkerParams {
        solvent_wetness: 0.35,
        edge_darkening: 0.45,
    });
    preset.watercolor_params = Some(WatercolorParams {
        water_level: 0.65,
        pigment_bleed: 0.35,
        fringe_intensity: 0.6,
        granulation: 0.5,
    });
    preset.oil_params = Some(OilImpastoParams {
        impasto_depth: 0.65,
        bristle_grooves: 0.55,
        specular_brilliance: 0.45,
        viscosity: 0.75,
        paint_depletion: 0.15,
    });
    preset.smudge_params = Some(SmudgeParams {
        mix_ratio: 0.75,
        color_pickup: 0.55,
        smudge_stretch: 0.85,
    });
    preset.blur_params = Some(BlurParams {
        blur_radius: 2.0,
        blur_strength: 0.8,
    });

    let encoded = serde_json::to_value(&preset).expect("material parameter blocks must serialize");
    let expected = [
        ("pencilParams", "graphiteHardness", "tiltShadingEnabled"),
        ("markerParams", "solventWetness", "edgeDarkening"),
        ("watercolorParams", "waterLevel", "pigmentBleed"),
        ("oilParams", "impastoDepth", "paintDepletion"),
        ("smudgeParams", "mixRatio", "colorPickup"),
        ("blurParams", "blurRadius", "blurStrength"),
    ];

    for (block, first_field, second_field) in expected {
        let parameters = encoded[block]
            .as_object()
            .expect("material parameter block must be an object");
        assert!(
            parameters.contains_key(first_field),
            "{block}.{first_field} missing"
        );
        assert!(
            parameters.contains_key(second_field),
            "{block}.{second_field} missing"
        );
        assert!(
            !parameters.keys().any(|key| key.contains('_')),
            "{block} must expose camelCase fields only"
        );
    }
}

#[test]
fn test_brush_preset_engine_and_category_enums_match_ui_contract_and_read_legacy_values() {
    let mut preset = BrushPreset::default();
    preset.engine_type = EngineType::OilImpasto;
    preset.category = BrushCategory::Paint;

    let encoded = serde_json::to_value(&preset).expect("brush preset must serialize");
    assert_eq!(encoded["engineType"], "oil_impasto");
    assert_eq!(encoded["category"], "paint");

    let mut legacy = encoded.clone();
    legacy["engineType"] = serde_json::Value::String("OilImpasto".to_string());
    legacy["category"] = serde_json::Value::String("Paint".to_string());

    let decoded: BrushPreset = serde_json::from_value(legacy)
        .expect("legacy PascalCase engine and category values must remain readable");
    assert_eq!(decoded.engine_type, EngineType::OilImpasto);
    assert_eq!(decoded.category, BrushCategory::Paint);

    let mut legacy_material = encoded;
    legacy_material["oilParams"] = serde_json::json!({
        "impasto_depth": 0.65,
        "bristle_grooves": 0.55,
        "specular_brilliance": 0.45,
        "viscosity": 0.75,
        "paint_depletion": 0.15
    });
    let decoded_legacy_material: BrushPreset = serde_json::from_value(legacy_material)
        .expect("legacy snake_case material parameters must remain readable");
    let oil = decoded_legacy_material
        .oil_params
        .expect("legacy oil params must be restored");
    assert_eq!(oil.impasto_depth, 0.65);
    assert_eq!(oil.bristle_grooves, 0.55);
    assert_eq!(oil.specular_brilliance, 0.45);
    assert_eq!(oil.viscosity, 0.75);
    assert_eq!(oil.paint_depletion, 0.15);
}
