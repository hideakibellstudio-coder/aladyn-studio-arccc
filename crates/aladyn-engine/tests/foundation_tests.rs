use aladyn_engine::*;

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
