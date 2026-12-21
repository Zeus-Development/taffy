//! Tests of the Viper fork's patches (see `PATCHES.md`), through `TaffyTree`. Each test sits under its patch's
//! marker comment and fails without that patch. Sizes are worked out by hand from Chrome's rules; a
//! layout unit is 1/64 px, Chrome's `LayoutUnit`. Taffy's rounding to whole pixels is disabled: Viper lays out without it.

use taffy::prelude::*;
use taffy::{LayoutFloat, Overflow, Point};

/// A content-box leaf with a 1px border on every side.
fn bordered(style: Style) -> Style {
    let border = Rect { left: length(1.0), right: length(1.0), top: length(1.0), bottom: length(1.0) };
    Style { box_sizing: BoxSizing::ContentBox, border, ..style }
}

// VIPER-PATCH(grid-fr-carry): fr tracks are sized in layout units as Blink's `ExpandFlexibleTracks` sizes them,
// each truncated with its remainder carried to the next flexible track.

/// The used widths, in layout units, of `count` 1fr columns of a grid `width` px wide with one item per column.
// VIPER-PATCH(layout-f64): layout numbers of the alias type.
fn fr_columns_in_units(width: f32, count: usize) -> Vec<LayoutFloat> {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    taffy.disable_rounding();
    let items: Vec<NodeId> = (0..count)
        .map(|_| taffy.new_leaf(Style { size: Size { width: auto(), height: length(5.0) }, ..Default::default() }))
        .collect::<Result<_, _>>()
        .unwrap();
    let grid = Style {
        display: Display::Grid,
        size: Size { width: length(width), height: auto() },
        grid_template_columns: (0..count).map(|_| fr(1.0)).collect(),
        ..Default::default()
    };
    let root = taffy.new_with_children(grid, &items).unwrap();
    taffy.compute_layout(root, Size::MAX_CONTENT).unwrap();
    items.iter().map(|item| taffy.layout(*item).unwrap().size.width * 64.0).collect()
}

/// Three 1fr tracks of 1232px (78,848 units, 26,282.67 a track) and of 752px (48,128 units, 16,042.67 a track),
/// Chrome's sizes in the development corpus case grid-17-item-margins.
#[test]
fn fr_tracks_carry_their_remainder() {
    assert_eq!(fr_columns_in_units(1232.0, 3), [26_282.0, 26_283.0, 26_282.0]);
    assert_eq!(fr_columns_in_units(752.0, 3), [16_042.0, 16_043.0, 16_043.0]);
}

/// Seventeen 1fr tracks of 10,879 units (639.94 a track) are 639, fifteen of 640 and 639 again: 10,878 units,
/// never more than the container. Blink loses the last remainder too: the `f32` share is 639.99998, and
/// `FLT_EPSILON` is below the float step at 640.
#[test]
fn fr_tracks_never_sum_to_more_than_the_container() {
    let columns = fr_columns_in_units(10_879.0 / 64.0, 17);
    let mut expected = vec![639.0];
    expected.extend([640.0; 15]);
    expected.push(639.0);
    assert_eq!(columns, expected);
    // VIPER-PATCH(layout-f64): layout numbers of the alias type.
    assert_eq!(columns.iter().sum::<LayoutFloat>(), 10_878.0);
}

// VIPER-PATCH(grid-baseline-margin): a baseline-aligned grid item's used margin is its own; the baseline shim
// only moves it.

/// Two items without a baseline, synthesized from their bottom edges: the 20px-high one moves down 20px to the
/// 40px-high one's baseline, and its margin-top stays 0.
#[test]
fn a_baseline_aligned_grid_item_keeps_its_own_margin() {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    taffy.disable_rounding();
    let high =
        taffy.new_leaf(Style { size: Size { width: auto(), height: length(40.0) }, ..Default::default() }).unwrap();
    let low =
        taffy.new_leaf(Style { size: Size { width: auto(), height: length(20.0) }, ..Default::default() }).unwrap();
    let grid = Style {
        display: Display::Grid,
        align_items: AlignItems::BASELINE,
        grid_template_columns: vec![length(100.0), length(100.0)],
        ..Default::default()
    };
    let root = taffy.new_with_children(grid, &[high, low]).unwrap();
    taffy.compute_layout(root, Size::MAX_CONTENT).unwrap();
    let low = taffy.layout(low).unwrap();
    assert_eq!(low.location.y, 20.0);
    assert_eq!(low.margin.top, 0.0);
    assert_eq!(taffy.layout(high).unwrap().margin.top, 0.0);
}

// VIPER-PATCH(flex-aspect-ratio): a flex item's automatic cross size follows its aspect ratio from its used main
// size, also in its line's cross size, and a definite cross size goes through the ratio in the box that
// `box-sizing` names (the development corpus case flex-20-aspect-ratio-items).

/// Lays out `children` in a flex container with `container`'s style and returns their border boxes as
/// `(x, y, width, height)`, then the container's.
// VIPER-PATCH(layout-f64): layout numbers of the alias type.
fn flex_boxes(container: Style, children: &[Style]) -> Vec<(LayoutFloat, LayoutFloat, LayoutFloat, LayoutFloat)> {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    taffy.disable_rounding();
    let items: Vec<NodeId> =
        children.iter().map(|style| taffy.new_leaf(style.clone())).collect::<Result<_, _>>().unwrap();
    let root = taffy.new_with_children(Style { display: Display::Flex, ..container }, &items).unwrap();
    taffy.compute_layout(root, Size::MAX_CONTENT).unwrap();
    items
        .iter()
        .chain([&root])
        .map(|node| {
            let layout = taffy.layout(*node).unwrap();
            (layout.location.x, layout.location.y, layout.size.width, layout.size.height)
        })
        .collect()
}

/// `flex: 0 0 90px; aspect-ratio: 1` with a 1px border is 92px high, and `flex: 1 1 0; aspect-ratio: 3` takes
/// 400 - 92 - 2 = 306px of content width, 102px high; the line, and so the container, is 104px high.
#[test]
fn a_flexed_items_cross_size_follows_its_ratio() {
    let start = Style {
        align_items: AlignItems::FLEX_START,
        size: Size { width: length(400.0), height: auto() },
        ..Default::default()
    };
    let fixed = bordered(Style {
        flex_grow: 0.0,
        flex_shrink: 0.0,
        flex_basis: length(90.0),
        aspect_ratio: Some(1.0),
        ..Default::default()
    });
    let grown = bordered(Style {
        flex_grow: 1.0,
        flex_shrink: 1.0,
        flex_basis: length(0.0),
        aspect_ratio: Some(3.0),
        ..Default::default()
    });
    let boxes = flex_boxes(start, &[fixed, grown]);
    assert_eq!(boxes, [(0.0, 0.0, 92.0, 92.0), (92.0, 0.0, 308.0, 104.0), (0.0, 0.0, 400.0, 104.0)]);
}

/// Stretched to 80px, a content-box item with a 1px border has a 78px content box: `aspect-ratio: 2` makes it 156px
/// wide (158px with the border), `1 / 2` 39px (41px).
#[test]
fn a_stretched_cross_size_goes_through_the_ratio_in_the_content_box() {
    let stretch = Style { size: Size { width: auto(), height: length(80.0) }, ..Default::default() };
    let wide = bordered(Style { aspect_ratio: Some(2.0), ..Default::default() });
    let narrow = bordered(Style { aspect_ratio: Some(0.5), ..Default::default() });
    let boxes = flex_boxes(stretch, &[wide, narrow]);
    assert_eq!(boxes[..2], [(0.0, 0.0, 158.0, 80.0), (158.0, 0.0, 41.0, 80.0)]);
}

/// A column's stretched 300px is 298px of content: `aspect-ratio: 4` makes it 74.5px high (76.5px with the border).
#[test]
fn a_columns_stretched_width_goes_through_the_ratio_in_the_content_box() {
    let column = Style {
        flex_direction: FlexDirection::Column,
        size: Size { width: length(300.0), height: auto() },
        ..Default::default()
    };
    let item = bordered(Style { aspect_ratio: Some(4.0), ..Default::default() });
    let boxes = flex_boxes(column, &[item]);
    assert_eq!(boxes, [(0.0, 0.0, 300.0, 76.5), (0.0, 0.0, 300.0, 76.5)]);
}

/// The height of `flex: 0 0 50px; aspect-ratio: 1` holding content 100px high, in a 400px row aligned as `align`,
/// with `item`'s extra style; the container's height second.
// VIPER-PATCH(layout-f64): layout numbers of the alias type.
fn tall_content_item(align: AlignItems, item: Style) -> (LayoutFloat, LayoutFloat) {
    let mut taffy: TaffyTree<LayoutFloat> = TaffyTree::new();
    taffy.disable_rounding();
    let style = Style { flex_grow: 0.0, flex_shrink: 0.0, flex_basis: length(50.0), aspect_ratio: Some(1.0), ..item };
    let leaf = taffy.new_leaf_with_context(style, 100.0).unwrap();
    let row = Style {
        display: Display::Flex,
        align_items: align,
        size: Size { width: length(400.0), height: auto() },
        ..Default::default()
    };
    let root = taffy.new_with_children(row, &[leaf]).unwrap();
    taffy
        .compute_layout_with_measure(root, Size::MAX_CONTENT, |input, _, height, _| {
            let content = height.map_or(0.0, |height| *height);
            let size = Size {
                width: input.known_dimensions.width.unwrap_or(10.0),
                height: input.known_dimensions.height.unwrap_or(content),
            };
            taffy::LayoutOutput::from_outer_size(size)
        })
        .unwrap();
    (taffy.layout(leaf).unwrap().size.height, taffy.layout(root).unwrap().size.height)
}

/// An item whose content is taller than its ratio size grows to it: its automatic minimum size in the
/// ratio-dependent axis is its min-content size (CSS Box Sizing 4, `aspect-ratio`), in its line and in its used
/// size. An explicit `min-height` or a scroll container keeps the ratio size.
#[test]
fn an_aspect_ratio_item_grows_to_its_content_unless_its_minimum_is_set() {
    for align in [AlignItems::FLEX_START, AlignItems::CENTER] {
        assert_eq!(tall_content_item(align, Style::default()), (100.0, 100.0));
        let zero = Style { min_size: Size { width: auto(), height: length(0.0) }, ..Default::default() };
        assert_eq!(tall_content_item(align, zero), (50.0, 50.0));
        let hidden = Style { overflow: Point { x: Overflow::Hidden, y: Overflow::Hidden }, ..Default::default() };
        assert_eq!(tall_content_item(align, hidden), (50.0, 50.0));
    }
}

// VIPER-PATCH(last-baseline): `align-items` and `align-self: last baseline` in flex and grid containers; block, flex
// and grid containers report their last baselines (CSS Box Alignment 3 §9, and the Flexbox 1 and Grid 2 Editor's
// Drafts' container baselines, read 2026-10-23).

/// A line of text, 20px high with its baseline 16px down: a flex row holding a 10 × 16 leaf, whose baseline is
/// synthesized from the leaf's bottom edge.
fn text_line(taffy: &mut TaffyTree<()>) -> NodeId {
    let glyphs =
        taffy.new_leaf(Style { size: Size { width: length(10.0), height: length(16.0) }, ..Default::default() });
    let line =
        Style { display: Display::Flex, size: Size { width: auto(), height: length(20.0) }, ..Default::default() };
    taffy.new_with_children(line, &[glyphs.unwrap()]).unwrap()
}

/// A block of `lines` text lines with `padding_bottom`: its last baseline is 20 × (lines - 1) + 16px down.
fn paragraph(taffy: &mut TaffyTree<()>, lines: usize, padding_bottom: f32, align_self: Option<AlignSelf>) -> NodeId {
    let children: Vec<NodeId> = (0..lines).map(|_| text_line(taffy)).collect();
    let padding = Rect { left: zero(), right: zero(), top: zero(), bottom: length(padding_bottom) };
    let style = Style { display: Display::Block, padding, align_self, ..Default::default() };
    taffy.new_with_children(style, &children).unwrap()
}

/// Lays out `root` and returns the `(y, height)` of each of `nodes`.
// VIPER-PATCH(layout-f64): layout numbers of the alias type.
fn heights(taffy: &mut TaffyTree<()>, root: NodeId, nodes: &[NodeId]) -> Vec<(LayoutFloat, LayoutFloat)> {
    taffy.disable_rounding();
    taffy.compute_layout(root, Size::MAX_CONTENT).unwrap();
    nodes
        .iter()
        .map(|node| taffy.layout(*node).map(|layout| (layout.location.y, layout.size.height)).unwrap())
        .collect()
}

/// A container of `display` whose items align on their last baselines.
fn last_baseline_container(display: Display) -> Style {
    let columns = if display == Display::Grid { vec![auto(), auto(), auto()] } else { Vec::new() };
    Style { display, align_items: AlignItems::LAST_BASELINE, grid_template_columns: columns, ..Default::default() }
}

/// One line with 10px of padding below (last baseline 16, 14px below it) and three lines (last baseline 56, 4px
/// below it): the group is 56 + 14 = 70px high, and each item's last baseline is 14px above its end, so the
/// one-line item is 70 - 14 - 16 = 40px down. Aligned at the end instead, the row would be 60px and the item 30px
/// down.
#[test]
fn flex_items_align_on_their_last_baselines() {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    let one = paragraph(&mut taffy, 1, 10.0, None);
    let three = paragraph(&mut taffy, 3, 0.0, None);
    let root = taffy.new_with_children(last_baseline_container(Display::Flex), &[one, three]).unwrap();
    assert_eq!(heights(&mut taffy, root, &[one, three, root]), [(40.0, 30.0), (0.0, 60.0), (0.0, 70.0)]);
}

/// The same two items in one grid row: the row is 70px high and the one-line item 40px down.
#[test]
fn grid_items_align_on_their_last_baselines() {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    let one = paragraph(&mut taffy, 1, 10.0, None);
    let three = paragraph(&mut taffy, 3, 0.0, None);
    let root = taffy.new_with_children(last_baseline_container(Display::Grid), &[one, three]).unwrap();
    assert_eq!(heights(&mut taffy, root, &[one, three, root]), [(40.0, 30.0), (0.0, 60.0), (0.0, 70.0)]);
}

/// A wrapping flex container 10px wide holding a one-line and a two-line block, on two lines, with 5px of padding
/// below: its last baseline is its last line's last item's, 20 + 36 = 56px down, 9px above its end. Beside it, a
/// one-line block with 20px of padding below (24px below its baseline): the group is 56 + 24 = 80px high.
#[test]
fn a_flex_container_reports_its_last_lines_baseline() {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    let first = paragraph(&mut taffy, 1, 0.0, None);
    let second = paragraph(&mut taffy, 2, 0.0, None);
    let padding = Rect { left: zero(), right: zero(), top: zero(), bottom: length(5.0) };
    let nested = Style {
        display: Display::Flex,
        flex_wrap: FlexWrap::Wrap,
        padding,
        size: Size { width: length(10.0), height: auto() },
        ..Default::default()
    };
    let nested = taffy.new_with_children(nested, &[first, second]).unwrap();
    let beside = paragraph(&mut taffy, 1, 20.0, None);
    let root = taffy.new_with_children(last_baseline_container(Display::Flex), &[nested, beside]).unwrap();
    assert_eq!(heights(&mut taffy, root, &[nested, beside, root]), [(0.0, 65.0), (40.0, 40.0), (0.0, 80.0)]);
}

/// A grid container's last baseline is its last row's: a grid of two rows, a one-line and a two-line block, has
/// its last baseline 20 + 36 = 56px down, 4px above its end; beside it a one-line block with 20px of padding below.
#[test]
fn a_grid_container_reports_its_last_rows_baseline() {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    let first = paragraph(&mut taffy, 1, 0.0, None);
    let second = paragraph(&mut taffy, 2, 0.0, None);
    let nested = Style { display: Display::Grid, ..Default::default() };
    let nested = taffy.new_with_children(nested, &[first, second]).unwrap();
    let beside = paragraph(&mut taffy, 1, 20.0, None);
    let root = taffy.new_with_children(last_baseline_container(Display::Flex), &[nested, beside]).unwrap();
    assert_eq!(heights(&mut taffy, root, &[nested, beside, root]), [(0.0, 60.0), (40.0, 40.0), (0.0, 80.0)]);
}

/// An item without a baseline synthesizes its last baseline from its border box's bottom edge: a 30px leaf (0 below
/// its baseline) beside a one-line block with 10px of padding below (14px below): 30 + 14 = 44px, the block 14px
/// down. Aligned at the end, the row would be 30px high.
#[test]
fn an_item_without_a_baseline_synthesizes_its_last_baseline() {
    for display in [Display::Flex, Display::Grid] {
        let mut taffy: TaffyTree<()> = TaffyTree::new();
        let leaf = Style { size: Size { width: length(10.0), height: length(30.0) }, ..Default::default() };
        let leaf = taffy.new_leaf(leaf).unwrap();
        let one = paragraph(&mut taffy, 1, 10.0, None);
        let root = taffy.new_with_children(last_baseline_container(display), &[leaf, one]).unwrap();
        assert_eq!(heights(&mut taffy, root, &[leaf, one, root]), [(0.0, 30.0), (14.0, 30.0), (0.0, 44.0)]);
    }
}

/// `first baseline` and `last baseline` items on one line form two groups: the three-line `baseline` item stays at
/// the start, and the two `last baseline` items share a group 56 + 14 = 70px high.
#[test]
fn first_and_last_baseline_items_form_separate_groups() {
    for display in [Display::Flex, Display::Grid] {
        let mut taffy: TaffyTree<()> = TaffyTree::new();
        let first = paragraph(&mut taffy, 3, 0.0, Some(AlignSelf::BASELINE));
        let one = paragraph(&mut taffy, 1, 10.0, None);
        let three = paragraph(&mut taffy, 3, 0.0, None);
        let root = taffy.new_with_children(last_baseline_container(display), &[first, one, three]).unwrap();
        let expected = [(0.0, 60.0), (40.0, 30.0), (0.0, 60.0), (0.0, 70.0)];
        assert_eq!(heights(&mut taffy, root, &[first, one, three, root]), expected);
    }
}

/// A container of `display` holding a one-line block and, after it, a 10 × 40 leaf without a baseline. Its last
/// baseline is the block's, 16px down: the last item of its last line or row that has a baseline set (CSS Flexbox 1 and
/// CSS Grid 2 Editor's Drafts, "Flex Container Baselines" and "Grid Container Baselines", read 2026-10-23, step 3 with
/// "first" and "last" inverted), not one synthesized from the leaf, which comes last. Beside it, a one-line block with
/// 30px of padding below (34px below its baseline): the group is 16 + 34 = 50px high and both items sit at the top.
/// From the leaf's bottom edge, the group would be 40 + 34 = 74px high; aligned at the end, the container would be 10px
/// down.
#[test]
fn a_containers_last_baseline_comes_from_its_last_item_that_has_one() {
    for display in [Display::Flex, Display::Grid] {
        let mut taffy: TaffyTree<()> = TaffyTree::new();
        let block = paragraph(&mut taffy, 1, 0.0, None);
        let leaf = Style { size: Size { width: length(10.0), height: length(40.0) }, ..Default::default() };
        let leaf = taffy.new_leaf(leaf).unwrap();
        let columns = if display == Display::Grid { vec![auto(), auto()] } else { Vec::new() };
        let nested = Style { display, grid_template_columns: columns, ..Default::default() };
        let nested = taffy.new_with_children(nested, &[block, leaf]).unwrap();
        let beside = paragraph(&mut taffy, 1, 30.0, None);
        let root = taffy.new_with_children(last_baseline_container(Display::Flex), &[nested, beside]).unwrap();
        let expected = [(0.0, 40.0), (0.0, 50.0), (0.0, 50.0)];
        assert_eq!(heights(&mut taffy, root, &[nested, beside, root]), expected, "{display:?}");
    }
}

/// Lays out `root` and returns the `(x, width)` of each of `nodes`.
// VIPER-PATCH(layout-f64): layout numbers of the alias type.
fn widths(taffy: &mut TaffyTree<()>, root: NodeId, nodes: &[NodeId]) -> Vec<(LayoutFloat, LayoutFloat)> {
    taffy.disable_rounding();
    taffy.compute_layout(root, Size::MAX_CONTENT).unwrap();
    nodes.iter().map(|node| taffy.layout(*node).map(|layout| (layout.location.x, layout.size.width)).unwrap()).collect()
}

/// A leaf `width` px wide and 10px high with `margin_right`.
fn bar(taffy: &mut TaffyTree<()>, width: f32, margin_right: f32) -> NodeId {
    let margin = Rect { left: zero(), right: length(margin_right), top: zero(), bottom: zero() };
    let style = Style { size: Size { width: length(width), height: length(10.0) }, margin, ..Default::default() };
    taffy.new_leaf(style).unwrap()
}

/// `justify-self: last baseline` in a grid of two 100px columns: items with horizontal text have no baseline across
/// a column, so one is synthesized at the line-under edge of an axis-compatible writing mode, the border box's left
/// edge (CSS Box Alignment 3 §9.1), and the items whose areas end in one column share that group (§6.4, §9.2). The
/// group then takes its fallback alignment, `safe self-end` (§9.3): a 30px item with 10px of margin on the right and
/// a 50px item in the first column put their left edges 50px into it, the widest outer part flush with its end.
/// Alone in the second column, a 30px item is end-aligned. Aligned at the end, the 30px item would be at 60.
#[test]
fn grid_items_justify_on_their_last_baselines_by_column() {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    let narrow = bar(&mut taffy, 30.0, 10.0);
    let wide = bar(&mut taffy, 50.0, 0.0);
    let alone = bar(&mut taffy, 30.0, 0.0);
    let place = |row: i16, column: i16| Style {
        grid_row: Line { start: line(row), end: auto() },
        grid_column: Line { start: line(column), end: auto() },
        ..Default::default()
    };
    for (node, (row, column)) in [(narrow, (1, 1)), (wide, (2, 1)), (alone, (1, 2))] {
        let size = taffy.style(node).unwrap().size;
        let margin = taffy.style(node).unwrap().margin;
        taffy.set_style(node, Style { size, margin, ..place(row, column) }).unwrap();
    }
    let grid = Style {
        display: Display::Grid,
        justify_items: AlignItems::LAST_BASELINE,
        grid_template_columns: vec![length(100.0), length(100.0)],
        ..Default::default()
    };
    let root = taffy.new_with_children(grid, &[narrow, wide, alone]).unwrap();
    assert_eq!(widths(&mut taffy, root, &[narrow, wide, alone]), [(50.0, 30.0), (50.0, 50.0), (170.0, 30.0)]);
}

/// `align-items: last baseline` in a flex column 100px wide: as in a grid column, the items' baselines are
/// synthesized at their border boxes' left edges (CSS Box Alignment 3 §9.1), so a 30px and a 50px item both start
/// 50px in. Aligned at the end, the 30px item would be at 70.
#[test]
fn flex_column_items_align_on_synthesized_last_baselines() {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    let narrow = bar(&mut taffy, 30.0, 0.0);
    let wide = bar(&mut taffy, 50.0, 0.0);
    let column = Style {
        flex_direction: FlexDirection::Column,
        size: Size { width: length(100.0), height: auto() },
        ..last_baseline_container(Display::Flex)
    };
    let root = taffy.new_with_children(column, &[narrow, wide]).unwrap();
    assert_eq!(widths(&mut taffy, root, &[narrow, wide]), [(50.0, 30.0), (50.0, 50.0)]);
}

/// A group taller than its line takes the `safe` half of its fallback alignment, `safe self-end` (CSS Box Alignment
/// 3 §4.2, §4.4): a three-line item, 60px high, in a 20px flex line or grid row is start-aligned, where end alignment
/// would put it 40px above the line.
#[test]
fn an_overflowing_last_baseline_group_is_start_aligned() {
    for display in [Display::Flex, Display::Grid] {
        let mut taffy: TaffyTree<()> = TaffyTree::new();
        let three = paragraph(&mut taffy, 3, 0.0, None);
        let rows = if display == Display::Grid { vec![length(20.0)] } else { Vec::new() };
        let container = Style {
            size: Size { width: auto(), height: length(20.0) },
            grid_template_rows: rows,
            ..last_baseline_container(display)
        };
        let root = taffy.new_with_children(container, &[three]).unwrap();
        assert_eq!(heights(&mut taffy, root, &[three, root]), [(0.0, 60.0), (0.0, 20.0)], "{display:?}");
    }
}

/// `wrap-reverse` swaps a flex line's cross-start and cross-end, but a last-baseline group takes its items' fallback
/// alignment resolved to a physical side, `self-end`: the bottom (CSS Box Alignment 3 §9.3). In a 100px line the
/// shared last baseline is the group's largest descent, 14px, above the bottom: the three-line item sits 86 - 56 =
/// 30px down and the one-line item 86 - 16 = 70px down. At the top, they would sit at 0 and 40.
#[test]
fn a_wrap_reverse_rows_last_baseline_group_stays_at_the_bottom() {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    let one = paragraph(&mut taffy, 1, 10.0, None);
    let three = paragraph(&mut taffy, 3, 0.0, None);
    let container = Style {
        flex_wrap: FlexWrap::WrapReverse,
        size: Size { width: auto(), height: length(100.0) },
        ..last_baseline_container(Display::Flex)
    };
    let root = taffy.new_with_children(container, &[one, three]).unwrap();
    assert_eq!(heights(&mut taffy, root, &[one, three]), [(70.0, 30.0), (30.0, 60.0)]);
}

/// A container whose first line or row holds only a last-baseline group takes its first baseline from that group
/// (CSS Flexbox 1 and CSS Grid 2 Editor's Drafts, "Flex Container Baselines" and "Grid Container Baselines", step
/// 2): a three-line item and, after it, a one-line item with 10px of padding below share a last baseline 56px down,
/// so a one-line block beside the container in a `baseline` row sits 56 - 16 = 40px down. From the first item's
/// first baseline, 16px down, it would sit at the top.
#[test]
fn a_containers_first_baseline_can_come_from_its_last_baseline_group() {
    for display in [Display::Flex, Display::Grid] {
        let mut taffy: TaffyTree<()> = TaffyTree::new();
        let three = paragraph(&mut taffy, 3, 0.0, None);
        let one = paragraph(&mut taffy, 1, 10.0, None);
        let nested = taffy.new_with_children(last_baseline_container(display), &[three, one]).unwrap();
        let beside = paragraph(&mut taffy, 1, 0.0, None);
        let row = Style { display: Display::Flex, align_items: AlignItems::BASELINE, ..Default::default() };
        let root = taffy.new_with_children(row, &[nested, beside]).unwrap();
        let expected = [(0.0, 70.0), (40.0, 20.0), (0.0, 70.0)];
        assert_eq!(heights(&mut taffy, root, &[nested, beside, root]), expected, "{display:?}");
    }
}

// VIPER-PATCH(size-containment): size and inline-size containment. The box is sized as if it had no content, then
// its content is laid out in that size (CSS Containment 2 §3.1, "sizing as if empty" and "laying out in-place");
// inline-size containment does it in the inline axis only (§3.2).

use taffy::{compute_leaf_layout, BaselineSource, Contain};

/// A block of `width` × `height` px.
fn block(taffy: &mut TaffyTree<()>, width: f32, height: f32) -> NodeId {
    taffy.new_leaf(Style { size: Size { width: length(width), height: length(height) }, ..Default::default() }).unwrap()
}

/// A block container with `contain`, 5px of padding on every side, and `children`.
fn contained(taffy: &mut TaffyTree<()>, display: Display, contain: Contain, children: &[NodeId]) -> NodeId {
    let padding = Rect { left: length(5.0), right: length(5.0), top: length(5.0), bottom: length(5.0) };
    let style = Style { display, contain, padding, ..Default::default() };
    taffy.new_with_children(style, children).unwrap()
}

/// Lays out `root` and returns the `(width, height)` of each of `nodes`.
// VIPER-PATCH(layout-f64): layout numbers of the alias type.
fn sizes(taffy: &mut TaffyTree<()>, root: NodeId, nodes: &[NodeId]) -> Vec<(LayoutFloat, LayoutFloat)> {
    taffy.disable_rounding();
    taffy.compute_layout(root, Size::MAX_CONTENT).unwrap();
    nodes
        .iter()
        .map(|node| taffy.layout(*node).map(|layout| (layout.size.width, layout.size.height)).unwrap())
        .collect()
}

/// A flex row whose items keep their own heights (`align-items: flex-start`).
fn row() -> Style {
    Style { display: Display::Flex, align_items: AlignItems::FLEX_START, ..Default::default() }
}

/// In a 300px-wide block, a block with `contain: size` and 5px of padding, holding a 100 × 50 block, takes the
/// full width (stretching does not depend on content) and the height of its padding alone: 10px, where it would be
/// 60px. Its child is still laid out, at (5, 5), overflowing it.
#[test]
fn a_size_contained_block_is_as_high_as_if_it_were_empty() {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    let child = block(&mut taffy, 100.0, 50.0);
    let boxed = contained(&mut taffy, Display::Block, Contain::SIZE, &[child]);
    let width =
        Style { display: Display::Block, size: Size { width: length(300.0), height: auto() }, ..Default::default() };
    let root = taffy.new_with_children(width, &[boxed]).unwrap();
    assert_eq!(sizes(&mut taffy, root, &[boxed, child]), [(300.0, 10.0), (100.0, 50.0)]);
    assert_eq!(taffy.layout(child).unwrap().location, Point { x: 5.0, y: 5.0 });
}

/// As a flex item sized by its content (`flex-basis: auto`, `width: auto`), the same box is 10 × 10: its content
/// contributes nothing to its intrinsic sizes in either axis, where it would make it 110 × 60. Its explicit
/// `min-height: 20px` is still honoured (all its own properties are, §3.1).
#[test]
fn a_size_contained_flex_item_has_no_content_size() {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    let child = block(&mut taffy, 100.0, 50.0);
    let boxed = contained(&mut taffy, Display::Block, Contain::SIZE, &[child]);
    let child = block(&mut taffy, 100.0, 50.0);
    let tall = contained(&mut taffy, Display::Flex, Contain::SIZE, &[child]);
    taffy
        .set_style(
            tall,
            Style { min_size: Size { width: auto(), height: length(20.0) }, ..taffy.style(tall).unwrap().clone() },
        )
        .unwrap();
    let root = taffy.new_with_children(row(), &[boxed, tall]).unwrap();
    assert_eq!(sizes(&mut taffy, root, &[boxed, tall]), [(10.0, 10.0), (10.0, 20.0)]);
}

/// With `contain: inline-size` only its width is as if empty, 10px; its height then comes from its content laid out
/// in that width: a wrapping flex row of two 30 × 20 items in a 0px-wide content box puts them on two lines, so
/// the box is 40 + 10 = 50px high. Without containment it would be 70 × 30.
#[test]
fn an_inline_size_contained_box_lays_its_content_out_in_its_empty_width() {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    let items = [block(&mut taffy, 30.0, 20.0), block(&mut taffy, 30.0, 20.0)];
    let wrap = Style { display: Display::Flex, flex_wrap: FlexWrap::Wrap, ..Default::default() };
    let lines = taffy.new_with_children(wrap, &items).unwrap();
    let boxed = contained(&mut taffy, Display::Block, Contain::INLINE_SIZE, &[lines]);
    let root = taffy.new_with_children(row(), &[boxed]).unwrap();
    assert_eq!(sizes(&mut taffy, root, &[boxed, lines]), [(10.0, 50.0), (0.0, 40.0)]);
}

/// The size fixed by sizing as if empty is definite: content is laid out "into the now fixed-size containment box"
/// (§3.1). In a 300px-wide block, a `contain: size` block with `min-height: 40px` is 40px high, and its child's
/// `height: 50%` resolves against that, 20px, though the child holds a 30px block, which an indefinite height would
/// leave it at.
#[test]
fn a_size_contained_boxs_fixed_height_is_a_percentage_basis() {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    let content = block(&mut taffy, 10.0, 30.0);
    let half =
        Style { display: Display::Block, size: Size { width: auto(), height: percent(0.5) }, ..Default::default() };
    let child = taffy.new_with_children(half, &[content]).unwrap();
    let style = Style {
        display: Display::Block,
        contain: Contain::SIZE,
        min_size: Size { width: auto(), height: length(40.0) },
        ..Default::default()
    };
    let boxed = taffy.new_with_children(style, &[child]).unwrap();
    let width =
        Style { display: Display::Block, size: Size { width: length(300.0), height: auto() }, ..Default::default() };
    let root = taffy.new_with_children(width, &[boxed]).unwrap();
    assert_eq!(sizes(&mut taffy, root, &[boxed, child]), [(300.0, 40.0), (300.0, 20.0)]);
}

/// A grid with `contain: size` is sized as if it had no items, and an empty grid still has its explicit tracks: one
/// 100px column and an `auto` row, which is 0px without items. So the grid is 110 × 10, where its 200 × 50 item
/// would make it 110 × 60. In an `auto` column of an outer grid the same contained grid makes the column 110px.
#[test]
fn a_size_contained_grid_keeps_its_explicit_tracks() {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    let item = block(&mut taffy, 200.0, 50.0);
    let grid = contained(&mut taffy, Display::Grid, Contain::SIZE, &[item]);
    let columns = Style { grid_template_columns: vec![length(100.0)], ..taffy.style(grid).unwrap().clone() };
    taffy.set_style(grid, columns).unwrap();
    let outer = Style { display: Display::Grid, grid_template_columns: vec![auto()], ..row() };
    let root = taffy.new_with_children(outer, &[grid]).unwrap();
    assert_eq!(sizes(&mut taffy, root, &[grid, root]), [(110.0, 10.0), (110.0, 10.0)]);
}

/// A leaf with `contain: size` is sized without its measure function: it is only ever asked to lay its content out
/// in a definite available width (its 0px content box), never for its intrinsic size. With
/// `contain: inline-size` it is measured once its width, its padding's 10px, is known, and the measure function
/// answers 100px for a 0px-wide content box (text wrapped at every word, say). The leaf alone would measure
/// 80 × 40.
#[test]
fn a_size_contained_leaf_is_measured_only_in_its_contained_size() {
    use std::cell::Cell;
    for (contain, expected) in [(Contain::SIZE, (10.0, 10.0)), (Contain::INLINE_SIZE, (10.0, 110.0))] {
        let mut taffy: TaffyTree<()> = TaffyTree::new();
        taffy.disable_rounding();
        let padding = Rect { left: length(5.0), right: length(5.0), top: length(5.0), bottom: length(5.0) };
        let leaf = taffy.new_leaf(Style { contain, padding, ..Default::default() }).unwrap();
        let root = taffy.new_with_children(row(), &[leaf]).unwrap();
        let intrinsic_measures = Cell::new(0);
        // Like Viper's, the measure function reads the content box's available width.
        // VIPER-PATCH(layout-f64): layout numbers of the alias type.
        let measure = |_: Size<Option<LayoutFloat>>, available: Size<AvailableSpace>| {
            let width = match available.width {
                AvailableSpace::Definite(width) => Some(width),
                _ => None,
            };
            match width {
                Some(width) => Size { width, height: if width == 0.0 { 100.0 } else { 40.0 } },
                None => {
                    intrinsic_measures.set(intrinsic_measures.get() + 1);
                    Size { width: 80.0, height: 40.0 }
                }
            }
        };
        taffy
            .compute_layout_with_measure(root, Size::MAX_CONTENT, |inputs, _, _, style| {
                compute_leaf_layout(inputs, style, |_, _| 0.0, measure)
            })
            .unwrap();
        let size = taffy.layout(leaf).unwrap().size;
        assert_eq!((size.width, size.height), expected, "{contain:?}");
        assert_eq!(intrinsic_measures.get(), 0, "{contain:?}");
    }
}

// VIPER-PATCH(scroll-last-baseline): a block container that is a block-axis scroll container with
// `baseline-source: auto` has its last baseline at its block-end margin edge (CSS Box Alignment 3 §9.1).

/// A 40px-high block container that clips (`overflow: hidden`, a scroll container) with a 5px bottom margin, holding
/// one line of text, and `baseline_source`; `table` marks it as a table.
fn clipping(taffy: &mut TaffyTree<()>, display: Display, baseline_source: BaselineSource, table: bool) -> NodeId {
    let line = text_line(taffy);
    let margin = Rect { left: zero(), right: zero(), top: zero(), bottom: length(5.0) };
    let style = Style {
        display,
        item_is_table: table,
        overflow: Point { x: Overflow::Hidden, y: Overflow::Hidden },
        size: Size { width: auto(), height: length(40.0) },
        margin,
        baseline_source,
        ..Default::default()
    };
    taffy.new_with_children(style, &[line]).unwrap()
}

/// Beside a one-line paragraph with 10px of padding below (last baseline 16px down, 14px above its end), the
/// clipping block's last baseline is its margin edge, 45px down: the group's baselines meet 45px down, so the
/// paragraph sits 45 - 16 = 29px down, in flex and in grid. With `baseline-source: first` or `last`, or as a flex
/// container or a table, which are no block containers, the clipping box's last baseline is its line's, 16px down
/// and 29px above its margin edge, and the paragraph stays at the top.
#[test]
fn a_clipping_blocks_last_baseline_is_its_bottom_margin_edge() {
    let cases = [
        (Display::Block, BaselineSource::Auto, false, 29.0),
        (Display::Block, BaselineSource::First, false, 0.0),
        (Display::Block, BaselineSource::Last, false, 0.0),
        (Display::Flex, BaselineSource::Auto, false, 0.0),
        (Display::Block, BaselineSource::Auto, true, 0.0),
    ];
    for container in [Display::Flex, Display::Grid] {
        for (display, source, table, expected) in cases {
            let mut taffy: TaffyTree<()> = TaffyTree::new();
            let clip = clipping(&mut taffy, display, source, table);
            let paragraph = paragraph(&mut taffy, 1, 10.0, None);
            let root = taffy.new_with_children(last_baseline_container(container), &[clip, paragraph]).unwrap();
            let y = heights(&mut taffy, root, &[clip, paragraph]);
            assert_eq!(y, [(0.0, 40.0), (expected, 30.0)], "{container:?} {display:?} {source:?} {table}");
        }
    }
}

/// A block container's last baseline is its last in-flow child's (CSS 2.1 §10.8.1), so one ending with the clipping
/// block has its last baseline 45px down too: beside it in a last-baseline row the paragraph sits 29px down.
#[test]
fn a_containers_last_baseline_can_be_its_clipping_childs_margin_edge() {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    let clip = clipping(&mut taffy, Display::Block, BaselineSource::Auto, false);
    let outer = taffy.new_with_children(Style { display: Display::Block, ..Default::default() }, &[clip]).unwrap();
    let paragraph = paragraph(&mut taffy, 1, 10.0, None);
    let root = taffy.new_with_children(last_baseline_container(Display::Flex), &[outer, paragraph]).unwrap();
    assert_eq!(heights(&mut taffy, root, &[outer, paragraph]), [(0.0, 45.0), (29.0, 30.0)]);
}

// VIPER-PATCH(layout-float-alias): every layout number has the type `taffy::LayoutFloat`.
// VIPER-PATCH(layout-f64): the alias is `f64`; style values stay `f32` and widen exactly where they are resolved.

// VIPER-PATCH(layout-f64): this comment names the alias's widths.
/// The alias is `f64`, layout results have its type, and style values stay `f32`.
#[test]
fn layout_numbers_are_the_alias() {
    use std::any::TypeId;
    // VIPER-PATCH(layout-f64): layout numbers of the alias type.
    assert_eq!(TypeId::of::<LayoutFloat>(), TypeId::of::<f64>());
    let layout = Layout::new();
    let _: (Point<LayoutFloat>, Size<LayoutFloat>, Rect<LayoutFloat>) = (layout.location, layout.size, layout.padding);
    let _: LayoutFloat = layout.scrollbar_size.width;
    let available: Option<LayoutFloat> = AvailableSpace::Definite(10.5).into_option();
    assert_eq!(available, Some(10.5));
    let style_value: f32 = CompactLength::length(10.5).value();
    assert_eq!(style_value, 10.5);
    // VIPER-PATCH(layout-f64): layout numbers of the alias type.
    assert_eq!(CompactLength::length(10.5).layout_value(), 10.5);
}

// VIPER-PATCH(layout-f64): this comment names the alias's widths.
/// Two blocks 2^24px and 1px high stack in exact sums: the second sits at 2^24px and the container is
/// 2^24 + 1px high, which `f32` cannot hold (its next value after 2^24 is 2^24 + 2).
#[test]
// VIPER-PATCH(layout-f64): layout numbers of the alias type.
fn layout_sums_are_exact_beyond_f32() {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    taffy.disable_rounding();
    let block =
        |height: f32| Style { size: Size { width: length(10.0), height: length(height) }, ..Default::default() };
    let tall = taffy.new_leaf(block(16_777_216.0)).unwrap();
    let short = taffy.new_leaf(block(1.0)).unwrap();
    let root =
        taffy.new_with_children(Style { display: Display::Block, ..Default::default() }, &[tall, short]).unwrap();
    taffy.compute_layout(root, Size::MAX_CONTENT).unwrap();
    assert_eq!(taffy.layout(short).unwrap().location.y, 16_777_216.0);
    // VIPER-PATCH(layout-f64): the 1px above 2^24px is kept (an `f32` sum rounds it away, so the
    // difference would be 0).
    assert_eq!(taffy.layout(root).unwrap().size.height - 16_777_216.0, 1.0);
}

/// Three hundred blocks 100,000.015625px high (each exact in `f32`) stack exactly, to 30,000,004.6875px, a sum
/// that `f32` cannot hold.
#[test]
fn many_children_sum_exactly_in_layout_units() {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    taffy.disable_rounding();
    let block =
        |height: f32| Style { size: Size { width: length(10.0), height: length(height) }, ..Default::default() };
    let children: Vec<NodeId> = (0..300).map(|_| taffy.new_leaf(block(100_000.016)).unwrap()).collect();
    let root = taffy.new_with_children(Style { display: Display::Block, ..Default::default() }, &children).unwrap();
    taffy.compute_layout(root, Size::MAX_CONTENT).unwrap();
    // 100,000.016 is the `f32` 100,000.015625.
    let last = taffy.layout(children[299]).unwrap().location.y;
    assert_eq!(last, 299.0 * 100_000.015_625);
    assert_eq!(taffy.layout(root).unwrap().size.height, 300.0 * 100_000.015_625);
}

/// A size through an aspect ratio is a single-precision product, widened: 70px high at 50 / 35 is 100px wide,
/// as in `f32` (the `f64` product of the `f32` ratio is 100.0000024px).
#[test]
fn a_size_through_an_aspect_ratio_is_a_single_precision_product() {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    taffy.disable_rounding();
    let style = |position: Position| Style {
        position,
        size: Size { width: auto(), height: length(70.0) },
        aspect_ratio: Some(50.0 / 35.0),
        ..Default::default()
    };
    let flowed = taffy.new_leaf(style(Position::Relative)).unwrap();
    let absolute = taffy.new_leaf(style(Position::Absolute)).unwrap();
    let root =
        taffy.new_with_children(Style { display: Display::Block, ..Default::default() }, &[flowed, absolute]).unwrap();
    taffy.compute_layout(root, Size::MAX_CONTENT).unwrap();
    assert_eq!(taffy.layout(flowed).unwrap().size.width, 100.0);
    assert_eq!(taffy.layout(absolute).unwrap().size.width, 100.0);
}

// VIPER-PATCH(subgrid-placement): a subgridded axis uses the parent's tracks and line names, its items are placed in
// them and clamped into them, and they are laid out in the parent's final track sizes (CSS Grid 2 section 9).
mod subgrid {
    use taffy::prelude::*;
    use taffy::{
        compute_cached_layout, compute_grid_layout, compute_leaf_layout, compute_root_layout, Cache, CacheTree,
        Direction, GridAutoFlow, GridPlacement, GridTemplateArea, GridTemplateAreas, Layout, LayoutFloat, LayoutInput,
        LayoutOutput, Point, SubgridTracks,
    };

    /// A box of the test tree: a grid when its style says so, otherwise a leaf 10px high when its height is not
    /// known
    struct Node {
        style: Style<String>,
        children: Vec<usize>,
        cache: Cache,
        layout: Layout,
        tracks: Option<SubgridTracks<String>>,
    }

    /// A tree that gives subgrids their parent's tracks, which `TaffyTree` does not yet
    #[derive(Default)]
    struct Tree(Vec<Node>);

    impl Tree {
        fn add(&mut self, style: Style<String>, children: Vec<usize>) -> usize {
            let layout = Layout::with_order(0);
            self.0.push(Node { style, children, cache: Cache::new(), layout, tracks: None });
            self.0.len() - 1
        }

        fn leaf(&mut self, style: Style<String>) -> usize {
            self.add(style, vec![])
        }

        fn node(&self, id: NodeId) -> &Node {
            &self.0[usize::from(id)]
        }

        fn node_mut(&mut self, id: NodeId) -> &mut Node {
            &mut self.0[usize::from(id)]
        }

        /// `node`'s location and size, relative to its parent's border box
        fn rect(&self, node: usize) -> (LayoutFloat, LayoutFloat, LayoutFloat, LayoutFloat) {
            let layout = &self.0[node].layout;
            (layout.location.x, layout.location.y, layout.size.width, layout.size.height)
        }

        fn lay_out(&mut self, root: usize) {
            compute_root_layout(self, NodeId::from(root), Size::MAX_CONTENT);
        }
    }

    struct ChildIter(std::vec::IntoIter<usize>);
    impl Iterator for ChildIter {
        type Item = NodeId;
        fn next(&mut self) -> Option<NodeId> {
            self.0.next().map(NodeId::from)
        }
    }

    impl TraversePartialTree for Tree {
        type ChildIter<'a> = ChildIter;
        fn child_ids(&self, id: NodeId) -> ChildIter {
            ChildIter(self.node(id).children.clone().into_iter())
        }
        fn child_count(&self, id: NodeId) -> usize {
            self.node(id).children.len()
        }
        fn get_child_id(&self, id: NodeId, index: usize) -> NodeId {
            NodeId::from(self.node(id).children[index])
        }
    }

    impl LayoutPartialTree for Tree {
        type CoreContainerStyle<'a> = &'a Style<String>;
        type CustomIdent = String;
        fn get_core_container_style(&self, id: NodeId) -> &Style<String> {
            &self.node(id).style
        }
        fn set_unrounded_layout(&mut self, id: NodeId, layout: &Layout) {
            self.node_mut(id).layout = *layout;
        }
        fn resolve_calc_value(&self, _val: *const (), _basis: LayoutFloat) -> LayoutFloat {
            0.0
        }
        fn compute_child_layout(&mut self, id: NodeId, inputs: LayoutInput) -> LayoutOutput {
            compute_cached_layout(self, id, inputs, |tree, id, inputs| {
                if tree.node(id).style.display == Display::Grid {
                    return compute_grid_layout(tree, id, inputs);
                }
                compute_leaf_layout(
                    inputs,
                    &tree.node(id).style,
                    |_, _| 0.0,
                    |known, _| Size { width: known.width.unwrap_or(0.0), height: known.height.unwrap_or(10.0) },
                )
            })
        }
    }

    impl CacheTree for Tree {
        fn cache_get(&mut self, id: NodeId, inputs: &LayoutInput) -> Option<LayoutOutput> {
            self.node_mut(id).cache.get(inputs)
        }
        fn cache_store(&mut self, id: NodeId, inputs: &LayoutInput, output: LayoutOutput) {
            self.node_mut(id).cache.store(inputs, output)
        }
        fn cache_clear(&mut self, id: NodeId) {
            self.node_mut(id).cache.clear();
        }
    }

    impl taffy::LayoutContainingBlock for Tree {
        type OofItemStyle<'a> = &'a Style<String>;
        fn get_oof_item_style(&self, id: NodeId) -> &Style<String> {
            &self.node(id).style
        }
        fn clear_hoisted_children(&mut self, _id: NodeId) {}
        fn add_hoisted_children(&mut self, _id: NodeId, _hoisted: &[NodeId]) {}
    }

    impl taffy::LayoutGridContainer for Tree {
        type GridContainerStyle<'a> = &'a Style<String>;
        type GridItemStyle<'a> = &'a Style<String>;
        fn get_grid_container_style(&self, id: NodeId) -> &Style<String> {
            &self.node(id).style
        }
        fn get_grid_child_style(&self, id: NodeId) -> &Style<String> {
            &self.node(id).style
        }
        fn set_subgrid_tracks(&mut self, id: NodeId, tracks: Option<SubgridTracks<String>>) {
            let node = self.node_mut(id);
            if node.tracks != tracks {
                node.tracks = tracks;
                node.cache.clear();
            }
        }
        fn subgrid_tracks(&self, id: NodeId) -> Option<SubgridTracks<String>> {
            self.node(id).tracks.clone()
        }
    }

    fn columns(sizes: &[f32]) -> Vec<GridTemplateComponent<String>> {
        sizes.iter().map(|size| length(*size)).collect()
    }

    fn names(sets: &[&[&str]]) -> Vec<Vec<String>> {
        sets.iter().map(|set| set.iter().map(|name| name.to_string()).collect()).collect()
    }

    fn columns_at(start: i16, end: i16) -> Line<GridPlacement<String>> {
        Line { start: line(start), end: line(end) }
    }

    /// A grid with columns 50px, 100px and 150px and a 10px column gap (lines at 0, 60, 170 and 320) and rows of
    /// 10px, with one child
    fn parent(tree: &mut Tree, child: usize, style: Style<String>) -> usize {
        let parent = Style {
            display: Display::Grid,
            grid_template_columns: columns(&[50.0, 100.0, 150.0]),
            grid_auto_rows: vec![length(10.0)],
            gap: Size { width: length(10.0), height: zero() },
            ..style
        };
        tree.add(parent, vec![child])
    }

    /// A subgrid of its columns, with the 10px column gap of the parents here (`gap_normal` is false by default), so
    /// that its gutters are theirs
    fn subgrid_columns(style: Style<String>) -> Style<String> {
        Style {
            display: Display::Grid,
            grid_template_subgrid: Point { x: true, y: false },
            gap: Size { width: length(10.0), height: zero() },
            ..style
        }
    }

    /// Section 9: "the subgrid's own grid tracks are the parent's tracks it spans"; its items, auto-placed one per
    /// track, take the parent's widths and positions, gaps included.
    #[test]
    fn a_subgrids_columns_are_its_parents() {
        let mut tree = Tree::default();
        let items: Vec<usize> = (0..3).map(|_| tree.leaf(Style::default())).collect();
        let subgrid = Style { grid_column: columns_at(1, 4), ..subgrid_columns(Style::default()) };
        let subgrid = tree.add(subgrid, items.clone());
        let root = parent(&mut tree, subgrid, Style::default());
        tree.lay_out(root);
        assert_eq!(tree.rect(subgrid), (0.0, 0.0, 320.0, 10.0));
        assert_eq!(tree.rect(items[0]), (0.0, 0.0, 50.0, 10.0));
        assert_eq!(tree.rect(items[1]), (60.0, 0.0, 100.0, 10.0));
        assert_eq!(tree.rect(items[2]), (170.0, 0.0, 150.0, 10.0));
    }

    /// Section 9: the subgrid's margin, border and padding do not move its lines; its edge items keep clear of them.
    /// Spanning lines 2 to 4 (60 to 320) with a 3px left margin, a 2px left border and 5px left padding, its first
    /// track is 100 - 10 = 90px from x 70, and its second is the parent's third, at 170.
    #[test]
    fn a_subgrids_edge_items_keep_clear_of_its_margin_border_and_padding() {
        let mut tree = Tree::default();
        let items: Vec<usize> = (0..2).map(|_| tree.leaf(Style::default())).collect();
        let subgrid = Style {
            grid_column: columns_at(2, 4),
            margin: Rect { left: length(3.0), right: zero(), top: zero(), bottom: zero() },
            border: Rect { left: length(2.0), right: zero(), top: zero(), bottom: zero() },
            padding: Rect { left: length(5.0), right: zero(), top: zero(), bottom: zero() },
            ..subgrid_columns(Style::default())
        };
        let subgrid = tree.add(subgrid, items.clone());
        let root = parent(&mut tree, subgrid, Style::default());
        tree.lay_out(root);
        assert_eq!(tree.rect(subgrid), (63.0, 0.0, 257.0, 10.0));
        assert_eq!(tree.rect(items[0]), (7.0, 0.0, 90.0, 10.0));
        assert_eq!(tree.rect(items[1]), (107.0, 0.0, 150.0, 10.0));
    }

    /// Section 9: the subgrid's lines carry the parent's names in its span (explicit names and the implicit
    /// `<area>-start` and `<area>-end`) and its own `<line-name-list>`.
    #[test]
    fn a_subgrids_items_are_placed_by_the_parents_and_its_own_line_names() {
        let mut tree = Tree::default();
        let named = |start: &str, end: &str| Line {
            start: GridPlacement::NamedLine(start.to_string(), 1),
            end: GridPlacement::NamedLine(end.to_string(), 1),
        };
        let by_parent = tree.leaf(Style { grid_column: named("c", "d"), ..Style::default() });
        let by_own = tree.leaf(Style { grid_column: named("x", "y"), ..Style::default() });
        let by_area = tree.leaf(Style { grid_column: named("side-start", "side-end"), ..Style::default() });
        let subgrid = Style {
            grid_column: columns_at(2, 4),
            grid_template_column_names: names(&[&["x"], &["y"], &[]]),
            ..subgrid_columns(Style::default())
        };
        let subgrid = tree.add(subgrid, vec![by_parent, by_own, by_area]);
        let area =
            GridTemplateArea { name: "side".to_string(), row_start: 1, row_end: 2, column_start: 3, column_end: 4 };
        let root = parent(
            &mut tree,
            subgrid,
            Style {
                grid_template_column_names: names(&[&["a"], &["b"], &["c"], &["d"]]),
                grid_template_areas: Some(GridTemplateAreas { areas: vec![area], row_count: 1, column_count: 3 }),
                ..Style::default()
            },
        );
        tree.lay_out(root);
        assert_eq!(tree.rect(by_parent).0, 110.0);
        assert_eq!(tree.rect(by_parent).2, 150.0);
        assert_eq!(tree.rect(by_own).0, 0.0);
        assert_eq!(tree.rect(by_own).2, 100.0);
        assert_eq!(tree.rect(by_area).0, 110.0);
    }

    /// Section 9: a subgridded axis has no implicit tracks; an item placed beyond the span is clamped into it as in
    /// an overlarge grid: one ending beyond it ends at its last line, one entirely beyond it takes its last track.
    #[test]
    fn an_item_beyond_the_subgrids_span_is_clamped_into_it() {
        let mut tree = Tree::default();
        let beyond = tree.leaf(Style { grid_column: columns_at(5, 7), ..Style::default() });
        let across = tree.leaf(Style { grid_column: columns_at(1, 9), ..Style::default() });
        let subgrid = Style { grid_column: columns_at(1, 3), ..subgrid_columns(Style::default()) };
        let subgrid = tree.add(subgrid, vec![beyond, across]);
        let root = parent(&mut tree, subgrid, Style::default());
        tree.lay_out(root);
        assert_eq!(tree.rect(subgrid).2, 160.0);
        assert_eq!((tree.rect(beyond).0, tree.rect(beyond).2), (60.0, 100.0));
        assert_eq!((tree.rect(across).0, tree.rect(across).2), (0.0, 160.0));
    }

    /// Section 9: subgridded rows work as columns do: rows 20px and 30px with a 5px row gap.
    #[test]
    fn a_subgrids_rows_are_its_parents() {
        let mut tree = Tree::default();
        let items: Vec<usize> = (0..2).map(|_| tree.leaf(Style::default())).collect();
        let subgrid = Style {
            grid_row: columns_at(1, 3),
            grid_auto_flow: GridAutoFlow::Column,
            display: Display::Grid,
            grid_template_subgrid: Point { x: false, y: true },
            gap: Size { width: zero(), height: length(5.0) },
            ..Style::default()
        };
        let subgrid = tree.add(subgrid, items.clone());
        let root = Style {
            display: Display::Grid,
            size: Size { width: length(40.0), height: auto() },
            grid_template_rows: columns(&[20.0, 30.0]),
            gap: Size { width: zero(), height: length(5.0) },
            ..Style::default()
        };
        let root = tree.add(root, vec![subgrid]);
        tree.lay_out(root);
        assert_eq!(tree.rect(subgrid), (0.0, 0.0, 40.0, 55.0));
        assert_eq!(tree.rect(items[0]), (0.0, 0.0, 40.0, 20.0));
        assert_eq!(tree.rect(items[1]), (0.0, 25.0, 40.0, 30.0));
    }

    /// Section 9: a subgrid whose inline direction runs against its parent's takes the parent's columns in reverse:
    /// a right-to-left subgrid over 50px and 100px columns starts with the 100px one, on the right.
    #[test]
    fn a_right_to_left_subgrid_takes_its_parents_columns_in_reverse() {
        let mut tree = Tree::default();
        let items: Vec<usize> = (0..2).map(|_| tree.leaf(Style::default())).collect();
        let subgrid = Style {
            direction: Direction::Rtl,
            grid_column: columns_at(1, 3),
            gap: zero(),
            ..subgrid_columns(Style::default())
        };
        let subgrid = tree.add(subgrid, items.clone());
        let root = Style {
            display: Display::Grid,
            grid_template_columns: columns(&[50.0, 100.0]),
            grid_auto_rows: vec![length(10.0)],
            ..Style::default()
        };
        let root = tree.add(root, vec![subgrid]);
        tree.lay_out(root);
        assert_eq!(tree.rect(items[0]), (50.0, 0.0, 100.0, 10.0));
        assert_eq!(tree.rect(items[1]), (0.0, 0.0, 50.0, 10.0));
    }

    /// Section 9: a subgrid nested in a subgrid takes its tracks from it, which has them from its own parent.
    #[test]
    fn a_nested_subgrid_takes_the_outer_grids_tracks() {
        let mut tree = Tree::default();
        let item = tree.leaf(Style { grid_column: columns_at(2, 3), ..Style::default() });
        let inner = Style { grid_column: columns_at(1, 3), ..subgrid_columns(Style::default()) };
        let inner = tree.add(inner, vec![item]);
        let outer = Style { grid_column: columns_at(2, 4), ..subgrid_columns(Style::default()) };
        let outer = tree.add(outer, vec![inner]);
        let root = parent(&mut tree, outer, Style::default());
        tree.lay_out(root);
        assert_eq!(tree.rect(outer).0, 60.0);
        assert_eq!(tree.rect(inner), (0.0, 0.0, 260.0, 10.0));
        assert_eq!(tree.rect(item), (110.0, 0.0, 150.0, 10.0));
    }

    /// Section 9: a grid that is not a grid item is not a subgrid: its subgridded axis has implicit tracks only.
    #[test]
    fn a_subgrid_outside_a_grid_has_implicit_tracks() {
        let mut tree = Tree::default();
        let items: Vec<usize> = (0..2).map(|_| tree.leaf(Style::default())).collect();
        let root = Style { size: Size { width: length(80.0), height: auto() }, ..subgrid_columns(Style::default()) };
        let root = tree.add(root, items.clone());
        tree.lay_out(root);
        assert_eq!(tree.rect(items[0]), (0.0, 0.0, 80.0, 10.0));
        assert_eq!(tree.rect(items[1]), (0.0, 10.0, 80.0, 10.0));
    }

    /// A right-to-left grid with columns 50px and 100px and a 10px gap in 160px: the 50px column on the right
    /// (110 to 160), the 100px one on the left (0 to 100).
    fn right_to_left_parent(tree: &mut Tree, child: usize) -> usize {
        let root = Style {
            display: Display::Grid,
            direction: Direction::Rtl,
            size: Size { width: length(160.0), height: auto() },
            grid_template_columns: columns(&[50.0, 100.0]),
            grid_auto_rows: vec![length(10.0)],
            gap: Size { width: length(10.0), height: zero() },
            ..Style::default()
        };
        tree.add(root, vec![child])
    }

    /// The span's sizes from a right-to-left parent's used positions, gap included: a left-to-right subgrid takes
    /// the columns in reverse, its first track the parent's 100px one on the left.
    #[test]
    fn a_right_to_left_parent_gives_a_left_to_right_subgrid_its_columns_in_reverse() {
        let mut tree = Tree::default();
        let items: Vec<usize> = (0..2).map(|_| tree.leaf(Style::default())).collect();
        let subgrid =
            Style { direction: Direction::Ltr, grid_column: columns_at(1, 3), ..subgrid_columns(Style::default()) };
        let subgrid = tree.add(subgrid, items.clone());
        let root = right_to_left_parent(&mut tree, subgrid);
        tree.lay_out(root);
        assert_eq!(tree.rect(subgrid), (0.0, 0.0, 160.0, 10.0));
        assert_eq!(tree.rect(items[0]), (0.0, 0.0, 100.0, 10.0));
        assert_eq!(tree.rect(items[1]), (110.0, 0.0, 50.0, 10.0));
    }

    /// A right-to-left subgrid of a right-to-left parent keeps the parent's order: its first track is the 50px one
    /// on the right.
    #[test]
    fn a_right_to_left_parent_gives_a_right_to_left_subgrid_its_columns_in_order() {
        let mut tree = Tree::default();
        let items: Vec<usize> = (0..2).map(|_| tree.leaf(Style::default())).collect();
        let subgrid =
            Style { direction: Direction::Rtl, grid_column: columns_at(1, 3), ..subgrid_columns(Style::default()) };
        let subgrid = tree.add(subgrid, items.clone());
        let root = right_to_left_parent(&mut tree, subgrid);
        tree.lay_out(root);
        assert_eq!(tree.rect(items[0]), (110.0, 0.0, 50.0, 10.0));
        assert_eq!(tree.rect(items[1]), (0.0, 0.0, 100.0, 10.0));
    }

    /// A right-to-left subgrid's inline start is its right edge: over the parent's 100px and 150px columns (60 to
    /// 320) with a 3px right margin, a 2px right border and 5px right padding, its first track is the 150px column
    /// less 10px, ending at its content box's right edge (250), and its second the 100px column at 0.
    #[test]
    fn a_right_to_left_subgrids_start_edge_is_its_right_edge() {
        let mut tree = Tree::default();
        let items: Vec<usize> = (0..2).map(|_| tree.leaf(Style::default())).collect();
        let subgrid = Style {
            direction: Direction::Rtl,
            grid_column: columns_at(2, 4),
            margin: Rect { left: zero(), right: length(3.0), top: zero(), bottom: zero() },
            border: Rect { left: zero(), right: length(2.0), top: zero(), bottom: zero() },
            padding: Rect { left: zero(), right: length(5.0), top: zero(), bottom: zero() },
            ..subgrid_columns(Style::default())
        };
        let subgrid = tree.add(subgrid, items.clone());
        let root = parent(&mut tree, subgrid, Style::default());
        tree.lay_out(root);
        assert_eq!(tree.rect(subgrid), (60.0, 0.0, 257.0, 10.0));
        assert_eq!(tree.rect(items[0]), (110.0, 0.0, 140.0, 10.0));
        assert_eq!(tree.rect(items[1]), (0.0, 0.0, 100.0, 10.0));
    }

    /// Section 9: a subgrid is stretched in its subgridded axis whatever its aspect ratio: 10px high with
    /// `aspect-ratio: 1`, it is as wide as its three columns (320px), not 10px.
    #[test]
    fn a_subgrid_is_stretched_in_its_subgridded_axis_whatever_its_aspect_ratio() {
        let mut tree = Tree::default();
        let items: Vec<usize> = (0..3).map(|_| tree.leaf(Style::default())).collect();
        let subgrid = Style {
            grid_column: columns_at(1, 4),
            size: Size { width: auto(), height: length(10.0) },
            aspect_ratio: Some(1.0),
            ..subgrid_columns(Style::default())
        };
        let subgrid = tree.add(subgrid, items.clone());
        let root = parent(&mut tree, subgrid, Style::default());
        tree.lay_out(root);
        assert_eq!(tree.rect(subgrid), (0.0, 0.0, 320.0, 10.0));
    }

    /// The span's gutters include the parent's content distribution and are exact: four 50px columns spaced
    /// between in 300px have gutters of 100/3px, which no `f32` holds; the subgrid's items stand exactly where
    /// plain items in the same columns do.
    #[test]
    fn a_subgrids_gutters_take_the_parents_distributed_space_exactly() {
        let mut tree = Tree::default();
        let row = |row: i16| Line { start: line(row), end: line(row + 1) };
        let in_subgrid: Vec<usize> = (0..4).map(|_| tree.leaf(Style::default())).collect();
        let subgrid =
            Style { grid_column: columns_at(1, 5), grid_row: row(1), gap: zero(), ..subgrid_columns(Style::default()) };
        let subgrid = tree.add(subgrid, in_subgrid.clone());
        let plain: Vec<usize> = (0..4i16)
            .map(|at| {
                tree.leaf(Style { grid_column: columns_at(at + 1, at + 2), grid_row: row(2), ..Style::default() })
            })
            .collect();
        let root = Style {
            display: Display::Grid,
            size: Size { width: length(300.0), height: auto() },
            grid_template_columns: columns(&[50.0, 50.0, 50.0, 50.0]),
            grid_auto_rows: vec![length(10.0)],
            justify_content: taffy::JustifyContent::SPACE_BETWEEN,
            ..Style::default()
        };
        let root = tree.add(root, [vec![subgrid], plain.clone()].concat());
        tree.lay_out(root);
        assert_eq!(tree.rect(plain[1]).0, 50.0 + 100.0 / 3.0);
        for (item, plain) in in_subgrid.iter().zip(&plain) {
            assert_eq!((tree.rect(*item).0, tree.rect(*item).2), (tree.rect(*plain).0, tree.rect(*plain).2));
        }
    }

    /// The overlarge-grid clamp on the start side, and an auto-placed item, each alone in a subgrid over two columns
    /// (50px and 100px): an item at lines -9 to -8 lies entirely before the span and takes its first track, and an
    /// auto-placed item spanning three columns runs into a hypothetical implicit one and is cut at the span's last
    /// line.
    #[test]
    fn items_before_or_overflowing_the_subgrids_span_are_clamped_into_it() {
        let alone = |grid_column: Line<GridPlacement<String>>| {
            let mut tree = Tree::default();
            let item = tree.leaf(Style { grid_column, ..Style::default() });
            let subgrid = Style { grid_column: columns_at(1, 3), ..subgrid_columns(Style::default()) };
            let subgrid = tree.add(subgrid, vec![item]);
            let root = parent(&mut tree, subgrid, Style::default());
            tree.lay_out(root);
            (tree.rect(item).0, tree.rect(item).2)
        };
        assert_eq!(alone(columns_at(-9, -8)), (0.0, 50.0));
        assert_eq!(alone(Line { start: span(3), end: auto() }), (0.0, 160.0));
    }

    /// Two auto columns 10px apart, with one child
    fn auto_parent(tree: &mut Tree, child: usize) -> usize {
        let root = Style {
            display: Display::Grid,
            grid_template_columns: vec![auto(), auto()],
            grid_auto_rows: vec![length(10.0)],
            gap: Size { width: length(10.0), height: zero() },
            ..Style::default()
        };
        tree.add(root, vec![child])
    }

    /// A leaf `width` wide
    fn wide(tree: &mut Tree, width: f32) -> usize {
        tree.leaf(Style { size: Size { width: length(width), height: auto() }, ..Style::default() })
    }

    /// Section 9: a subgrid is empty for sizing in its subgridded axes, and its items size the parent's tracks
    /// there in its place: items 40px and 70px wide make the parent's auto columns 40px and 70px.
    #[test]
    fn a_subgrids_items_size_its_parents_tracks() {
        let mut tree = Tree::default();
        let items = vec![wide(&mut tree, 40.0), wide(&mut tree, 70.0)];
        let subgrid = Style { grid_column: columns_at(1, 3), ..subgrid_columns(Style::default()) };
        let subgrid = tree.add(subgrid, items.clone());
        let root = auto_parent(&mut tree, subgrid);
        tree.lay_out(root);
        assert_eq!(tree.rect(root).2, 120.0);
        assert_eq!(tree.rect(subgrid), (0.0, 0.0, 120.0, 10.0));
        assert_eq!(tree.rect(items[0]), (0.0, 0.0, 40.0, 10.0));
        assert_eq!(tree.rect(items[1]), (50.0, 0.0, 70.0, 10.0));
    }

    /// Section 9: the subgrid's margin, border and padding at an edge are extra margin on the items at that edge:
    /// a 5px left padding and a 3px right margin make the columns 45px and 73px, and the items keep their widths.
    #[test]
    fn a_subgrids_edges_are_extra_margin_on_its_edge_items() {
        let mut tree = Tree::default();
        let items = vec![wide(&mut tree, 40.0), wide(&mut tree, 70.0)];
        let subgrid = Style {
            grid_column: columns_at(1, 3),
            padding: Rect { left: length(5.0), right: zero(), top: zero(), bottom: zero() },
            margin: Rect { left: zero(), right: length(3.0), top: zero(), bottom: zero() },
            ..subgrid_columns(Style::default())
        };
        let subgrid = tree.add(subgrid, items.clone());
        let root = auto_parent(&mut tree, subgrid);
        tree.lay_out(root);
        assert_eq!(tree.rect(root).2, 128.0);
        assert_eq!(tree.rect(subgrid), (0.0, 0.0, 125.0, 10.0));
        assert_eq!(tree.rect(items[0]), (5.0, 0.0, 40.0, 10.0));
        assert_eq!(tree.rect(items[1]), (55.0, 0.0, 70.0, 10.0));
    }

    /// Section 9's example: in a 300px grid with 50px gaps and columns `100px 1fr`, a subgrid over both columns
    /// with a gap of 0 has columns 125px and 175px, with 25px 112.5px and 162.5px, and with 75px 87.5px and
    /// 137.5px: each gutter keeps its centre and the tracks take half the difference.
    #[test]
    fn a_subgrids_own_gap_keeps_the_parents_gutters_centred() {
        let first_and_second = |gap: f32| {
            let mut tree = Tree::default();
            let items: Vec<usize> = (0..2).map(|_| tree.leaf(Style::default())).collect();
            let subgrid = Style {
                grid_column: columns_at(1, 3),
                gap: Size { width: length(gap), height: zero() },
                ..subgrid_columns(Style::default())
            };
            let subgrid = tree.add(subgrid, items.clone());
            let root = Style {
                display: Display::Grid,
                size: Size { width: length(300.0), height: auto() },
                grid_template_columns: vec![length(100.0), fr(1.0)],
                grid_auto_rows: vec![length(10.0)],
                gap: Size { width: length(50.0), height: zero() },
                ..Style::default()
            };
            let root = tree.add(root, vec![subgrid]);
            tree.lay_out(root);
            ((tree.rect(items[0]).0, tree.rect(items[0]).2), (tree.rect(items[1]).0, tree.rect(items[1]).2))
        };
        assert_eq!(first_and_second(0.0), ((0.0, 125.0), (125.0, 175.0)));
        assert_eq!(first_and_second(25.0), ((0.0, 112.5), (137.5, 162.5)));
        assert_eq!(first_and_second(75.0), ((0.0, 87.5), (162.5, 137.5)));
    }

    /// Section 9: half the difference of the subgrid's gap from the parent's is extra margin on the items it
    /// separates: with a 30px gap over the parent's 10px, items 40px and 70px wide make the columns 50px and 80px.
    #[test]
    fn half_a_subgrids_gap_difference_is_extra_margin_on_its_items() {
        let mut tree = Tree::default();
        let items = vec![wide(&mut tree, 40.0), wide(&mut tree, 70.0)];
        let subgrid = Style {
            grid_column: columns_at(1, 3),
            gap: Size { width: length(30.0), height: zero() },
            ..subgrid_columns(Style::default())
        };
        let subgrid = tree.add(subgrid, items.clone());
        let root = auto_parent(&mut tree, subgrid);
        tree.lay_out(root);
        assert_eq!(tree.rect(root).2, 140.0);
        assert_eq!(tree.rect(items[0]), (0.0, 0.0, 40.0, 10.0));
        assert_eq!(tree.rect(items[1]), (70.0, 0.0, 70.0, 10.0));
    }

    /// Section 9: a subgrid's `normal` gap is its parent's, whatever `gap` holds: the gutters stay the parent's 10px
    /// and its items, 40px and 70px wide, get no extra margin.
    #[test]
    fn a_subgrids_normal_gap_is_its_parents() {
        let mut tree = Tree::default();
        let items = vec![wide(&mut tree, 40.0), wide(&mut tree, 70.0)];
        let subgrid = Style {
            grid_column: columns_at(1, 3),
            gap: Size { width: length(30.0), height: zero() },
            gap_normal: Size { width: true, height: false },
            ..subgrid_columns(Style::default())
        };
        let subgrid = tree.add(subgrid, items.clone());
        let root = auto_parent(&mut tree, subgrid);
        tree.lay_out(root);
        assert_eq!(tree.rect(root).2, 120.0);
        assert_eq!(tree.rect(items[0]), (0.0, 0.0, 40.0, 10.0));
        assert_eq!(tree.rect(items[1]), (50.0, 0.0, 70.0, 10.0));
    }

    /// Section 9: the extra margins add up through nested subgrids: an item 60px wide in a subgrid with a 4px left
    /// padding, nested in the second column of a subgrid with a 2px right padding, makes that column 66px.
    #[test]
    fn a_nested_subgrids_items_size_the_outer_grids_tracks() {
        let mut tree = Tree::default();
        let item = wide(&mut tree, 60.0);
        let inner = Style {
            grid_column: columns_at(2, 3),
            padding: Rect { left: length(4.0), right: zero(), top: zero(), bottom: zero() },
            ..subgrid_columns(Style::default())
        };
        let inner = tree.add(inner, vec![item]);
        let first = wide(&mut tree, 40.0);
        let outer = Style {
            grid_column: columns_at(1, 3),
            padding: Rect { left: zero(), right: length(2.0), top: zero(), bottom: zero() },
            ..subgrid_columns(Style::default())
        };
        let outer = tree.add(outer, vec![first, inner]);
        let root = auto_parent(&mut tree, outer);
        tree.lay_out(root);
        assert_eq!(tree.rect(root).2, 116.0);
        assert_eq!(tree.rect(first), (0.0, 0.0, 40.0, 10.0));
        assert_eq!(tree.rect(inner), (50.0, 0.0, 64.0, 10.0));
        assert_eq!(tree.rect(item), (4.0, 0.0, 60.0, 10.0));
    }

    /// Section 9: a subgrid's items size the parent's rows as they do its columns: items 20px and 30px high make
    /// the parent's auto rows 20px and 30px.
    #[test]
    fn a_subgrids_items_size_its_parents_rows() {
        let mut tree = Tree::default();
        let high = |tree: &mut Tree, height: f32| {
            tree.leaf(Style { size: Size { width: auto(), height: length(height) }, ..Style::default() })
        };
        let items = vec![high(&mut tree, 20.0), high(&mut tree, 30.0)];
        let subgrid = Style {
            grid_row: columns_at(1, 3),
            grid_auto_flow: GridAutoFlow::Column,
            display: Display::Grid,
            grid_template_subgrid: Point { x: false, y: true },
            gap: Size { width: zero(), height: length(5.0) },
            ..Style::default()
        };
        let subgrid = tree.add(subgrid, items.clone());
        let root = Style {
            display: Display::Grid,
            size: Size { width: length(40.0), height: auto() },
            grid_template_rows: vec![auto(), auto()],
            gap: Size { width: zero(), height: length(5.0) },
            ..Style::default()
        };
        let root = tree.add(root, vec![subgrid]);
        tree.lay_out(root);
        assert_eq!(tree.rect(root).3, 55.0);
        assert_eq!(tree.rect(items[0]), (0.0, 0.0, 40.0, 20.0));
        assert_eq!(tree.rect(items[1]), (0.0, 25.0, 40.0, 30.0));
    }

    /// Section 9: a subgrid's items size the parent's tracks only in its subgridded axes, so the item of a subgrid
    /// of its columns is in the subgrid's own row, not in the parent's row's baseline-sharing group: the parent's
    /// baseline-aligned item 20px high stays at the top beside a baseline-aligned subgrid item 50px high.
    #[test]
    fn a_column_subgrids_item_shares_no_baseline_with_the_parents_row() {
        let mut tree = Tree::default();
        let high = |tree: &mut Tree, height: f32, column: Line<GridPlacement<String>>| {
            let size = Size { width: auto(), height: length(height) };
            tree.leaf(Style { grid_column: column, align_self: Some(AlignSelf::BASELINE), size, ..Style::default() })
        };
        let first = high(&mut tree, 20.0, columns_at(1, 2));
        let inner = high(&mut tree, 50.0, Line { start: auto(), end: auto() });
        let subgrid = Style { grid_column: columns_at(2, 3), gap: zero(), ..subgrid_columns(Style::default()) };
        let subgrid = tree.add(subgrid, vec![inner]);
        let root = Style {
            display: Display::Grid,
            grid_template_columns: columns(&[100.0, 100.0]),
            grid_template_rows: vec![auto()],
            ..Style::default()
        };
        let root = tree.add(root, vec![first, subgrid]);
        tree.lay_out(root);
        assert_eq!(tree.rect(first), (0.0, 0.0, 100.0, 20.0));
        assert_eq!(tree.rect(inner), (0.0, 0.0, 100.0, 50.0));
    }

    /// Section 9 with a right-to-left subgrid: its items size the parent's columns in reverse, and its left padding
    /// (its inline-end edge) is extra margin on the item at its last line: items 40px and 70px wide make the
    /// columns 75px (70 + 5) and 40px.
    #[test]
    fn a_right_to_left_subgrids_items_size_the_parents_columns_in_reverse() {
        let mut tree = Tree::default();
        let items = vec![wide(&mut tree, 40.0), wide(&mut tree, 70.0)];
        let subgrid = Style {
            direction: Direction::Rtl,
            grid_column: columns_at(1, 3),
            padding: Rect { left: length(5.0), right: zero(), top: zero(), bottom: zero() },
            ..subgrid_columns(Style::default())
        };
        let subgrid = tree.add(subgrid, items.clone());
        let root = auto_parent(&mut tree, subgrid);
        tree.lay_out(root);
        assert_eq!(tree.rect(root).2, 125.0);
        assert_eq!(tree.rect(items[0]), (85.0, 0.0, 40.0, 10.0));
        assert_eq!(tree.rect(items[1]), (5.0, 0.0, 70.0, 10.0));
    }

    /// Section 12.1: an item's height is measured against its own column, which in a subgrid of its rows is the
    /// subgrid's own: in a subgrid of its rows with own columns `100px 100px`, an `aspect-ratio: 1` item in its second
    /// column makes the parent's auto row 100px, not the 200px of the subgrid's whole width.
    #[test]
    fn a_row_subgrids_item_is_measured_in_its_own_column() {
        let mut tree = Tree::default();
        let square = tree.leaf(Style { grid_column: columns_at(2, 3), aspect_ratio: Some(1.0), ..Style::default() });
        let subgrid = Style {
            display: Display::Grid,
            grid_row: columns_at(1, 2),
            grid_template_subgrid: Point { x: false, y: true },
            grid_template_columns: columns(&[100.0, 100.0]),
            ..Style::default()
        };
        let subgrid = tree.add(subgrid, vec![square]);
        let root = Style {
            display: Display::Grid,
            grid_template_columns: columns(&[200.0]),
            grid_template_rows: vec![auto()],
            ..Style::default()
        };
        let root = tree.add(root, vec![subgrid]);
        tree.lay_out(root);
        assert_eq!(tree.rect(root).3, 100.0);
        assert_eq!(tree.rect(square), (100.0, 0.0, 100.0, 100.0));
    }

    /// Section 12.1: a subgrid of its rows with one own column measures its items in that column, which is the area
    /// when it is flexible
    #[test]
    fn a_row_subgrids_item_is_measured_in_its_one_own_column() {
        for (column, size) in [(length(50.0), 50.0), (fr(1.0), 200.0)] {
            let mut tree = Tree::default();
            let square = tree.leaf(Style { aspect_ratio: Some(1.0), ..Style::default() });
            let subgrid = Style {
                display: Display::Grid,
                grid_template_subgrid: Point { x: false, y: true },
                grid_template_columns: vec![column],
                ..Style::default()
            };
            let subgrid = tree.add(subgrid, vec![square]);
            let root = Style {
                display: Display::Grid,
                grid_template_columns: columns(&[200.0]),
                grid_template_rows: vec![auto()],
                ..Style::default()
            };
            let root = tree.add(root, vec![subgrid]);
            tree.lay_out(root);
            assert_eq!(tree.rect(root).3, size);
            assert_eq!(tree.rect(square), (0.0, 0.0, size, size));
        }
    }

    /// Section 12.1: a subgrid of its rows narrower than its area, by its width or its maximum width, sizes its own
    /// column in its own box and measures its items there, not across the area; one with neither fills the area
    #[test]
    fn a_row_subgrids_item_is_measured_in_its_own_box() {
        let cases: [(Dimension, LengthPercentageAuto, LayoutFloat); 3] =
            [(length(50.0), auto(), 50.0), (auto(), length(50.0), 50.0), (auto(), auto(), 200.0)];
        for (width, max_width, size) in cases {
            let mut tree = Tree::default();
            let square = tree.leaf(Style { aspect_ratio: Some(1.0), ..Style::default() });
            let subgrid = Style {
                display: Display::Grid,
                grid_template_subgrid: Point { x: false, y: true },
                size: Size { width, height: auto() },
                max_size: Size { width: max_width, height: auto() },
                ..Style::default()
            };
            let subgrid = tree.add(subgrid, vec![square]);
            let root = Style {
                display: Display::Grid,
                grid_template_columns: columns(&[200.0]),
                grid_template_rows: vec![auto()],
                ..Style::default()
            };
            let root = tree.add(root, vec![subgrid]);
            tree.lay_out(root);
            assert_eq!(tree.rect(root).3, size);
            assert_eq!(tree.rect(square), (0.0, 0.0, size, size));
        }
    }

    /// Section 12.1: the items of a subgrid of its rows size the parent's rows each in its own column: over two auto
    /// rows, an `aspect-ratio: 1` item in the second of own columns `100px 100px` makes the first row 100px and a
    /// 30px-high item in the first column the second row 30px, rather than the subgrid's 130px spread over both.
    #[test]
    fn a_row_subgrids_items_size_the_parents_rows_in_their_own_columns() {
        let mut tree = Tree::default();
        let square = Style { grid_row: columns_at(1, 2), grid_column: columns_at(2, 3), ..Style::default() };
        let square = tree.leaf(Style { aspect_ratio: Some(1.0), ..square });
        let size = Size { width: auto(), height: length(30.0) };
        let low =
            tree.leaf(Style { grid_row: columns_at(2, 3), grid_column: columns_at(1, 2), size, ..Style::default() });
        let subgrid = Style {
            display: Display::Grid,
            grid_row: columns_at(1, 3),
            grid_template_subgrid: Point { x: false, y: true },
            grid_template_columns: columns(&[100.0, 100.0]),
            ..Style::default()
        };
        let subgrid = tree.add(subgrid, vec![square, low]);
        let root = Style {
            display: Display::Grid,
            grid_template_columns: columns(&[200.0]),
            grid_template_rows: vec![auto(), auto()],
            ..Style::default()
        };
        let root = tree.add(root, vec![subgrid]);
        tree.lay_out(root);
        assert_eq!(tree.rect(root).3, 130.0);
        assert_eq!(tree.rect(square), (100.0, 0.0, 100.0, 100.0));
        assert_eq!(tree.rect(low), (0.0, 100.0, 100.0, 30.0));
    }

    /// Section 12.1, step 3: the items of a subgrid of its columns size the parent's columns again once each is
    /// measured in its own row: over two auto columns, `aspect-ratio: 1` items in own rows `50px 100px` make the
    /// columns 100px (the item in the second row) and 50px (the one in the first), rather than 75px each.
    #[test]
    fn a_column_subgrids_items_size_the_parents_columns_in_their_own_rows() {
        let mut tree = Tree::default();
        let square = |tree: &mut Tree, row: i16, column: i16| {
            let placed = Style {
                grid_row: columns_at(row, row + 1),
                grid_column: columns_at(column, column + 1),
                ..Style::default()
            };
            tree.leaf(Style { aspect_ratio: Some(1.0), ..placed })
        };
        let items = vec![square(&mut tree, 2, 1), square(&mut tree, 1, 2)];
        let subgrid = Style {
            display: Display::Grid,
            grid_column: columns_at(1, 3),
            grid_template_subgrid: Point { x: true, y: false },
            grid_template_rows: columns(&[50.0, 100.0]),
            ..Style::default()
        };
        let subgrid = tree.add(subgrid, items.clone());
        let root = Style {
            display: Display::Grid,
            grid_template_columns: vec![auto(), auto()],
            grid_template_rows: vec![auto()],
            ..Style::default()
        };
        let root = tree.add(root, vec![subgrid]);
        tree.lay_out(root);
        assert_eq!(tree.rect(root).2, 150.0);
        assert_eq!(tree.rect(items[0]), (0.0, 50.0, 100.0, 100.0));
        assert_eq!(tree.rect(items[1]), (100.0, 0.0, 50.0, 50.0));
    }

    /// A subgrid of its columns, with no gap, in a grid of one auto column and one row `row` px high
    fn column_subgrid_in(tree: &mut Tree, subgrid: Style<String>, items: Vec<usize>, row: f32) -> (usize, usize) {
        let subgrid = Style { grid_column: columns_at(1, 2), gap: zero(), ..subgrid_columns(subgrid) };
        let subgrid = tree.add(subgrid, items);
        let root = Style {
            display: Display::Grid,
            grid_template_columns: vec![auto()],
            grid_template_rows: columns(&[row]),
            ..Style::default()
        };
        (tree.add(root, vec![subgrid]), subgrid)
    }

    /// Section 12.1, step 1: a subgrid of its columns in a 100px row measures its items in its own rows, not in the
    /// row: an `aspect-ratio: 1` item in the second of own rows `50px 50px`, or `50% 50%`, makes the auto column 50px.
    #[test]
    fn a_column_subgrids_items_size_the_parents_columns_in_their_own_rows_of_a_fixed_row() {
        for rows in [columns(&[50.0, 50.0]), vec![percent(0.5), percent(0.5)]] {
            let mut tree = Tree::default();
            let square = tree.leaf(Style { aspect_ratio: Some(1.0), grid_row: columns_at(2, 3), ..Style::default() });
            let subgrid = Style { grid_template_rows: rows, ..Style::default() };
            let (root, _) = column_subgrid_in(&mut tree, subgrid, vec![square], 100.0);
            tree.lay_out(root);
            assert_eq!(tree.rect(root).2, 50.0);
            assert_eq!(tree.rect(square), (0.0, 50.0, 50.0, 50.0));
        }
    }

    /// Section 12.1, step 1: a subgrid of its columns aligned to the start of a 100px row is as high as its content,
    /// so an `aspect-ratio: 1` item with `min-height: 30px` is measured in a 30px own row and makes the column 30px.
    #[test]
    fn a_column_subgrid_aligned_to_the_start_of_its_row_measures_its_items_in_its_own_height() {
        let mut tree = Tree::default();
        let min_size = Size { width: auto(), height: length(30.0) };
        let square = tree.leaf(Style { aspect_ratio: Some(1.0), min_size, ..Style::default() });
        let subgrid = Style { align_self: Some(AlignSelf::START), ..Style::default() };
        let (root, subgrid) = column_subgrid_in(&mut tree, subgrid, vec![square], 100.0);
        tree.lay_out(root);
        assert_eq!(tree.rect(root), (0.0, 0.0, 30.0, 100.0));
        assert_eq!(tree.rect(subgrid), (0.0, 0.0, 30.0, 30.0));
        assert_eq!(tree.rect(square), (0.0, 0.0, 30.0, 30.0));
    }

    /// Section 12.1: the items of a right-to-left subgrid of its columns size the parent's columns in their own rows,
    /// the subgrid's first column being the parent's second: `aspect-ratio: 1` items in own rows `50px 100px` make
    /// the parent's first column 50px (the item in the subgrid's second column, first row) and its second 100px.
    #[test]
    fn a_right_to_left_column_subgrids_items_size_the_parents_columns_in_their_own_rows() {
        let mut tree = Tree::default();
        let square = |tree: &mut Tree, row: i16, column: i16| {
            let placed = Style {
                grid_row: columns_at(row, row + 1),
                grid_column: columns_at(column, column + 1),
                ..Style::default()
            };
            tree.leaf(Style { aspect_ratio: Some(1.0), ..placed })
        };
        let items = vec![square(&mut tree, 2, 1), square(&mut tree, 1, 2)];
        let subgrid = Style {
            direction: Direction::Rtl,
            grid_column: columns_at(1, 3),
            gap: zero(),
            grid_template_rows: columns(&[50.0, 100.0]),
            ..subgrid_columns(Style::default())
        };
        let subgrid = tree.add(subgrid, items.clone());
        let root = Style {
            display: Display::Grid,
            grid_template_columns: vec![auto(), auto()],
            grid_template_rows: vec![auto()],
            ..Style::default()
        };
        let root = tree.add(root, vec![subgrid]);
        tree.lay_out(root);
        assert_eq!(tree.rect(root).2, 150.0);
        assert_eq!(tree.rect(items[0]), (50.0, 50.0, 100.0, 100.0));
        assert_eq!(tree.rect(items[1]), (0.0, 0.0, 50.0, 50.0));
    }

    /// Section 9: a subgrid's size constraints do not apply in its subgridded axis, and its aspect ratio sizes nothing
    /// in the other, where it fills its 200px column: its `aspect-ratio: 1` item makes the auto row 200px.
    #[test]
    fn a_row_subgrids_aspect_ratio_does_not_narrow_its_items() {
        let mut tree = Tree::default();
        let square = tree.leaf(Style { aspect_ratio: Some(1.0), ..Style::default() });
        let subgrid = Style {
            display: Display::Grid,
            grid_template_subgrid: Point { x: false, y: true },
            aspect_ratio: Some(4.0),
            ..Style::default()
        };
        let subgrid = tree.add(subgrid, vec![square]);
        let root = Style {
            display: Display::Grid,
            grid_template_columns: columns(&[200.0]),
            grid_template_rows: vec![auto()],
            ..Style::default()
        };
        let root = tree.add(root, vec![subgrid]);
        tree.lay_out(root);
        assert_eq!(tree.rect(root).3, 200.0);
        assert_eq!(tree.rect(square), (0.0, 0.0, 200.0, 200.0));
    }

    /// A subgrid of its rows, inside a subgrid of both axes, in a grid of one 200px column and an auto row
    fn row_subgrid_in_both(tree: &mut Tree, inner: Style<String>, items: Vec<usize>) -> usize {
        let inner = Style { display: Display::Grid, grid_template_subgrid: Point { x: false, y: true }, ..inner };
        let inner = tree.add(inner, items);
        let outer =
            Style { display: Display::Grid, grid_template_subgrid: Point { x: true, y: true }, ..Style::default() };
        let outer = tree.add(outer, vec![inner]);
        let root = Style {
            display: Display::Grid,
            grid_template_columns: columns(&[200.0]),
            grid_template_rows: vec![auto()],
            ..Style::default()
        };
        tree.add(root, vec![outer])
    }

    /// Section 12.1: a subgrid of its rows inside a subgrid of both axes measures its items in its own column, `100px`
    /// of `100px 100px`, or in its own 50px width: its `aspect-ratio: 1` item makes the row 100px, or 50px.
    #[test]
    fn a_row_subgrid_inside_a_subgrid_of_both_axes_measures_its_items_in_its_own_columns() {
        let mut tree = Tree::default();
        let square = tree.leaf(Style { aspect_ratio: Some(1.0), grid_column: columns_at(2, 3), ..Style::default() });
        let inner = Style { grid_template_columns: columns(&[100.0, 100.0]), ..Style::default() };
        let root = row_subgrid_in_both(&mut tree, inner, vec![square]);
        tree.lay_out(root);
        assert_eq!(tree.rect(root).3, 100.0);
        assert_eq!(tree.rect(square), (100.0, 0.0, 100.0, 100.0));

        let mut tree = Tree::default();
        let square = tree.leaf(Style { aspect_ratio: Some(1.0), ..Style::default() });
        let inner = Style { size: Size { width: length(50.0), height: auto() }, ..Style::default() };
        let root = row_subgrid_in_both(&mut tree, inner, vec![square]);
        tree.lay_out(root);
        assert_eq!(tree.rect(root).3, 50.0);
        assert_eq!(tree.rect(square), (0.0, 0.0, 50.0, 50.0));
    }

    /// Section 12.1: a subgrid of its columns inside a subgrid of its rows measures its items in its own rows: an
    /// `aspect-ratio: 1` item in the second of own rows `50px 50px` makes the outer grid's auto column 50px.
    #[test]
    fn a_column_subgrid_inside_a_row_subgrid_measures_its_items_in_its_own_rows() {
        let mut tree = Tree::default();
        let square = tree.leaf(Style { aspect_ratio: Some(1.0), grid_row: columns_at(2, 3), ..Style::default() });
        let inner =
            Style { gap: zero(), grid_template_rows: columns(&[50.0, 50.0]), ..subgrid_columns(Style::default()) };
        let inner = tree.add(inner, vec![square]);
        let outer =
            Style { display: Display::Grid, grid_template_subgrid: Point { x: false, y: true }, ..Style::default() };
        let outer = tree.add(outer, vec![inner]);
        let root = Style {
            display: Display::Grid,
            grid_template_columns: vec![auto()],
            grid_template_rows: vec![auto()],
            ..Style::default()
        };
        let root = tree.add(root, vec![outer]);
        tree.lay_out(root);
        assert_eq!(tree.rect(root).2, 50.0);
        assert_eq!(tree.rect(outer).2, 50.0);
        assert_eq!(tree.rect(square), (0.0, 50.0, 50.0, 50.0));
    }
}

// VIPER-PATCH(float-beside-earlier-float): a float that starts beside an earlier, shorter float and reaches below
// it is recorded down to its own bottom, so what lies below the shorter float is still placed beside it or cleared
// past it (CSS 2.1 sections 9.5 and 9.5.1).
mod float_beside_earlier_float {
    use taffy::prelude::*;
    use taffy::style::{Clear, Direction, Float, FloatDirection};
    use taffy::{FloatContext, LayoutFloat};

    /// A block box.
    fn block() -> Style {
        Style { display: Display::Block, ..Default::default() }
    }

    /// A float context 300px wide.
    fn context() -> FloatContext {
        let mut context = FloatContext::new();
        context.set_width(300.0);
        context
    }

    /// Places a `width` × `height` float at `min_y` in a containing block with `insets`, and returns its (x, y).
    fn place(
        context: &mut FloatContext,
        size: (LayoutFloat, LayoutFloat),
        min_y: LayoutFloat,
        insets: [LayoutFloat; 2],
        direction: FloatDirection,
    ) -> (LayoutFloat, LayoutFloat) {
        let size = Size { width: size.0, height: size.1 };
        let point = context.place_floated_box(size, min_y, insets, direction, Clear::None);
        (point.x, point.y)
    }

    /// A right float 40px tall beside a left one 20px tall still narrows the content at y 30, below the left
    /// float, and no longer at its own bottom.
    #[test]
    fn a_float_on_the_other_side_keeps_its_part_below_the_shorter_float() {
        let mut context = context();
        place(&mut context, (100.0, 20.0), 0.0, [0.0, 0.0], FloatDirection::Left);
        assert_eq!(place(&mut context, (50.0, 40.0), 0.0, [0.0, 0.0], FloatDirection::Right), (250.0, 0.0));
        assert!(context.has_active_floats(30.0));
        let slot = context.find_content_slot(30.0, [0.0, 0.0], Clear::None, None);
        assert_eq!((slot.x, slot.y, slot.width), (0.0, 30.0, 250.0));
        assert!(!context.has_active_floats(40.0));
    }

    /// A left float stacked beside a shorter left float: a third left float at y 25, below the first, goes to the
    /// right of the second (rule 2), and the content there starts after it.
    #[test]
    fn a_float_on_the_same_side_keeps_its_part_below_the_shorter_float() {
        let mut context = context();
        place(&mut context, (100.0, 20.0), 0.0, [0.0, 0.0], FloatDirection::Left);
        assert_eq!(place(&mut context, (30.0, 40.0), 0.0, [0.0, 0.0], FloatDirection::Left), (100.0, 0.0));
        let slot = context.find_content_slot(30.0, [0.0, 0.0], Clear::None, None);
        assert_eq!((slot.x, slot.width), (130.0, 170.0));
        assert_eq!(place(&mut context, (20.0, 10.0), 25.0, [0.0, 0.0], FloatDirection::Left), (130.0, 25.0));
    }

    /// The part below holds no float on the other side: content of a containing block without the floats' 20px
    /// left inset starts at the edge there.
    #[test]
    fn the_part_below_has_no_inset_on_the_other_side() {
        let mut context = context();
        place(&mut context, (100.0, 20.0), 0.0, [20.0, 0.0], FloatDirection::Left);
        assert_eq!(place(&mut context, (50.0, 40.0), 0.0, [20.0, 0.0], FloatDirection::Right), (250.0, 0.0));
        let slot = context.find_content_slot(30.0, [0.0, 0.0], Clear::None, None);
        assert_eq!((slot.x, slot.width), (0.0, 250.0));
    }

    /// A box that establishes a formatting context and clears both sides at y 25 is placed below the taller
    /// float's bottom, 40, not at 25.
    #[test]
    fn a_cleared_formatting_context_goes_below_the_taller_float() {
        let mut context = context();
        place(&mut context, (100.0, 20.0), 0.0, [0.0, 0.0], FloatDirection::Left);
        place(&mut context, (50.0, 40.0), 0.0, [0.0, 0.0], FloatDirection::Right);
        let slot = context.find_bfc_slot(25.0, [0.0, 0.0], [0.0, 0.0], Direction::Ltr, Clear::Both, None);
        assert_eq!((slot.x, slot.y, slot.border_width), (0.0, 40.0, 300.0));
    }

    /// Issue #1128's reproduction in a 300px block: a first block 10px tall whose 50 × 30 float hangs out of it,
    /// then a block with a 50 × 100 float (beside the first, at x 50, y 10), a 25px block of content, and an
    /// `extra` box after them. Returns the second block's border box and the extra box's, both (x, y, w, h).
    fn beside_a_hanging_float(extra: Style) -> [(LayoutFloat, LayoutFloat, LayoutFloat, LayoutFloat); 2] {
        let mut taffy: TaffyTree<()> = TaffyTree::new();
        taffy.disable_rounding();
        let float = |height: f32| Style {
            display: Display::Block,
            float: Float::Left,
            size: Size { width: length(50.0), height: length(height) },
            ..Default::default()
        };
        let line = |height: f32| Style { size: Size { width: auto(), height: length(height) }, ..block() };
        let first = [taffy.new_leaf(float(30.0)).unwrap(), taffy.new_leaf(line(10.0)).unwrap()];
        let first = taffy.new_with_children(block(), &first).unwrap();
        let extra = taffy.new_leaf(extra).unwrap();
        let second = [taffy.new_leaf(float(100.0)).unwrap(), taffy.new_leaf(line(25.0)).unwrap(), extra];
        let second = taffy.new_with_children(block(), &second).unwrap();
        let root = Style { size: Size { width: length(300.0), height: auto() }, ..block() };
        let root = taffy.new_with_children(root, &[first, second]).unwrap();
        taffy.compute_layout(root, Size::MAX_CONTENT).unwrap();
        let rect = |node: NodeId| {
            let layout = taffy.layout(node).unwrap();
            (layout.location.x, layout.location.y, layout.size.width, layout.size.height)
        };
        [rect(second), rect(extra)]
    }

    /// A cleared flow root 5px tall goes below the 100px float (at y 100 in the second block, 110 in the root), and
    /// the second block grows to hold it; upstream put it right after the content, at y 25.
    #[test]
    fn a_cleared_flow_root_beside_a_hanging_float_goes_below_the_taller_float() {
        let cleared = Style {
            display: Display::FlowRoot,
            clear: Clear::Both,
            size: Size { width: auto(), height: length(5.0) },
            ..Default::default()
        };
        let [second, cleared] = beside_a_hanging_float(cleared);
        assert_eq!(second, (0.0, 10.0, 300.0, 105.0));
        assert_eq!(cleared, (0.0, 100.0, 300.0, 5.0));
    }

    /// A flow root after the content, at y 35 in the root, below the first float, stays beside the 100px float: it
    /// starts at its right edge, x 100; upstream gave it the whole width.
    #[test]
    fn a_flow_root_beside_a_hanging_float_stays_beside_the_taller_float() {
        let beside = Style {
            display: Display::FlowRoot,
            size: Size { width: auto(), height: length(5.0) },
            ..Default::default()
        };
        let [_, beside] = beside_a_hanging_float(beside);
        assert_eq!(beside, (100.0, 25.0, 200.0, 5.0));
    }
}

// VIPER-PATCH(shrink-to-fit-percentages): a float with `width: auto` resolves its children's percentages against its
// width once it is known (CSS Sizing 3 section 5.2.1), as Chrome does; upstream resolved them against no width, as
// `auto`.
mod shrink_to_fit_percentages {
    use taffy::prelude::*;
    use taffy::style::Float;
    use taffy::LayoutFloat;

    /// A block 10px tall of `style` (its width `auto` unless `style` gives one).
    fn child(style: Style) -> Style {
        Style { display: Display::Block, size: Size { width: style.size.width, height: length(10.0) }, ..style }
    }

    /// Lays out, in a 300px block, a left float with `width: auto` holding a 100px block and `children`, and returns
    /// the float's width and each child's border-box width.
    fn widths(children: Vec<Style>) -> (LayoutFloat, Vec<LayoutFloat>) {
        let mut taffy: TaffyTree<()> = TaffyTree::new();
        taffy.disable_rounding();
        let wide = child(Style { size: Size { width: length(100.0), height: auto() }, ..Default::default() });
        let mut ids = vec![taffy.new_leaf(wide).unwrap()];
        ids.extend(children.into_iter().map(|style| taffy.new_leaf(style).unwrap()));
        let float = Style { display: Display::Block, float: Float::Left, ..Default::default() };
        let float = taffy.new_with_children(float, &ids).unwrap();
        let root = Style {
            display: Display::Block,
            size: Size { width: length(300.0), height: auto() },
            ..Default::default()
        };
        let root = taffy.new_with_children(root, &[float]).unwrap();
        taffy.compute_layout(root, Size::MAX_CONTENT).unwrap();
        let width = |node: NodeId| taffy.layout(node).unwrap().size.width;
        (width(float), ids[1..].iter().map(|node| width(*node)).collect())
    }

    /// A `width: 50%` child adds nothing to the float's width, which its 100px sibling sets, and is then half of
    /// it, 50px; upstream stretched it to 100px.
    #[test]
    fn a_percentage_child_of_a_float_is_its_share_of_the_floats_width() {
        let half = child(Style { size: Size { width: percent(0.5), height: auto() }, ..Default::default() });
        assert_eq!(widths(vec![half]), (100.0, vec![50.0]));
    }

    /// A content-box child 50px wide with `padding-left: 10%` is 60px wide: its padding is 10% of the float's
    /// width; upstream left the padding out of its border box, 50px.
    #[test]
    fn a_percentage_padding_widens_a_content_box_child_of_a_float() {
        let padding = Rect { left: percent(0.1), right: zero(), top: zero(), bottom: zero() };
        let padded = child(Style {
            box_sizing: BoxSizing::ContentBox,
            size: Size { width: length(50.0), height: auto() },
            padding,
            ..Default::default()
        });
        assert_eq!(widths(vec![padded]), (100.0, vec![60.0]));
    }
}

// VIPER-PATCH(indefinite-calc-percentage): a `calc()` padding or margin whose percentage basis is indefinite keeps
// its lengths, its percentage taken as zero.
mod indefinite_calc_percentage {
    use taffy::prelude::*;
    use taffy::{
        compute_leaf_layout, LayoutFloat, LayoutInput, Line, RequestedAxis, ResolveOrZero, RunMode, SizingMode,
    };

    /// The handle of the one `calc()` these tests use (aligned to 8 bytes, as `calc()` handles must be).
    static HANDLE: u64 = 0;

    fn handle() -> *const () {
        std::ptr::from_ref(&HANDLE).cast()
    }

    /// `calc(2% + 6px)` of `basis`.
    fn two_percent_plus_six(_: *const (), basis: LayoutFloat) -> LayoutFloat {
        0.02 * basis + 6.0
    }

    /// The min-content border-box width of a leaf whose content is 50px wide and whose `padding-right` is
    /// `calc(2% + 6px)`, its percentage basis `parent_width`.
    fn min_content_width(parent_width: Option<LayoutFloat>) -> LayoutFloat {
        let padding = Rect { left: zero(), right: LengthPercentage::calc(handle()), top: zero(), bottom: zero() };
        let style: Style = Style { padding, ..Default::default() };
        let inputs = LayoutInput {
            run_mode: RunMode::ComputeSize,
            sizing_mode: SizingMode::InherentSize,
            axis: RequestedAxis::Horizontal,
            known_dimensions: Size::NONE,
            known_dimensions_are_definite: Size { width: false, height: false },
            parent_size: Size { width: parent_width, height: None },
            available_space: Size { width: AvailableSpace::MinContent, height: AvailableSpace::MaxContent },
            vertical_margins_are_collapsible: Line::FALSE,
        };
        let output =
            compute_leaf_layout(inputs, &style, two_percent_plus_six, |_, _| Size { width: 50.0, height: 10.0 });
        output.size.width
    }

    /// With no percentage basis, the `calc(2% + 6px)` padding adds its 6px to the 50px content (Chrome's 56px);
    /// upstream dropped the whole `calc()`, 50px.
    #[test]
    fn a_calc_padding_of_an_indefinite_basis_keeps_its_length() {
        assert_eq!(min_content_width(None), 56.0);
    }

    /// With a 200px basis the `calc()` resolves as before: 4px plus 6px.
    #[test]
    fn a_calc_padding_of_a_definite_basis_resolves_against_it() {
        assert_eq!(min_content_width(Some(200.0)), 60.0);
    }

    /// A margin's `calc()` keeps its length too, while `auto` and a lone percentage still resolve to zero.
    #[test]
    fn a_calc_margin_of_an_indefinite_basis_keeps_its_length() {
        assert_eq!(LengthPercentageAuto::calc(handle()).resolve_or_zero(None, two_percent_plus_six), 6.0);
        assert_eq!(LengthPercentageAuto::calc(handle()).resolve_or_zero(Some(100.0), two_percent_plus_six), 8.0);
        assert_eq!(LengthPercentageAuto::AUTO.resolve_or_zero(None, two_percent_plus_six), 0.0);
        assert_eq!(LengthPercentageAuto::percent(0.5).resolve_or_zero(None, two_percent_plus_six), 0.0);
    }
}

// VIPER-PATCH(aspect-ratio-layout-unit), VIPER-PATCH(aspect-ratio-limits), VIPER-PATCH(aspect-ratio-content-minimum):
// a box's preferred aspect ratio in block, leaf and flex layout as Chrome lays out the corpus designs
// block-15-aspect-ratio and flex-20-aspect-ratio-items (CSS Sizing 4, `aspect-ratio`).
mod aspect_ratio {
    use taffy::prelude::*;
    use taffy::{compute_leaf_layout, LayoutFloat, Overflow, Point};

    /// Lays out `root` in `taffy`, each leaf measured as content as high as its context (0 without one), and
    /// returns the border-box size of each of `nodes`.
    fn sizes(taffy: &mut TaffyTree<LayoutFloat>, root: NodeId, nodes: &[NodeId]) -> Vec<(LayoutFloat, LayoutFloat)> {
        taffy.disable_rounding();
        taffy
            .compute_layout_with_measure(root, Size::MAX_CONTENT, |inputs, _, content, style| {
                let height = content.map_or(0.0, |height| *height);
                compute_leaf_layout(
                    inputs,
                    style,
                    |_, _| 0.0,
                    |known, _| Size { width: known.width.unwrap_or(0.0), height: known.height.unwrap_or(height) },
                )
            })
            .unwrap();
        nodes
            .iter()
            .map(|node| taffy.layout(*node).map(|layout| (layout.size.width, layout.size.height)).unwrap())
            .collect()
    }

    /// The border-box sizes of `boxes` laid out as the children of a block 1000px wide, then each laid out alone
    /// as the root, each a leaf with content `content` px high and then a block container holding a box that
    /// high: `[child leaf, child container, root leaf, root container]` per box.
    fn block_sizes(boxes: &[Style], content: LayoutFloat) -> Vec<[(LayoutFloat, LayoutFloat); 4]> {
        boxes
            .iter()
            .map(|style| {
                let mut taffy: TaffyTree<LayoutFloat> = TaffyTree::new();
                let filler =
                    Style { size: Size { width: auto(), height: length(content as f32) }, ..Default::default() };
                let leaf = taffy.new_leaf_with_context(style.clone(), content).unwrap();
                let inner = taffy.new_leaf(filler.clone()).unwrap();
                let container = taffy.new_with_children(style.clone(), &[inner]).unwrap();
                let block = Style {
                    display: Display::Block,
                    size: Size { width: length(1000.0), height: auto() },
                    ..Default::default()
                };
                let root = taffy.new_with_children(block, &[leaf, container]).unwrap();
                let [child_leaf, child_container] = sizes(&mut taffy, root, &[leaf, container])[..] else { panic!() };
                let mut alone: TaffyTree<LayoutFloat> = TaffyTree::new();
                let root_leaf = alone.new_leaf_with_context(style.clone(), content).unwrap();
                let root_leaf = sizes(&mut alone, root_leaf, &[root_leaf])[0];
                let inner = alone.new_leaf(filler).unwrap();
                let root_container = alone.new_with_children(style.clone(), &[inner]).unwrap();
                let root_container = sizes(&mut alone, root_container, &[root_container])[0];
                [child_leaf, child_container, root_leaf, root_container]
            })
            .collect()
    }

    /// A block `width` px wide, `aspect-ratio: ratio`, with `extra`'s other styles.
    fn ratio_box(width: f32, ratio: f32, extra: Style) -> Style {
        Style {
            display: Display::Block,
            size: Size { width: length(width), height: auto() },
            aspect_ratio: Some(ratio),
            ..extra
        }
    }

    // VIPER-PATCH(aspect-ratio-layout-unit): a size through a ratio is truncated to the layout unit.

    /// A flex column 505.59375px wide stretches its 1px-bordered content-box `aspect-ratio: 4` item: 503.59375px of
    /// content is 125.8984375px high, 125.890625px in layout units as Blink's `MulDiv` truncates (127.890625px with
    /// the border); and a 568.796875px-wide block's `aspect-ratio: 16 / 9` child is 319.9375px high, not 319.948px.
    #[test]
    fn a_size_through_an_aspect_ratio_is_truncated_to_the_layout_unit() {
        let mut taffy: TaffyTree<LayoutFloat> = TaffyTree::new();
        let item = Style {
            box_sizing: BoxSizing::ContentBox,
            border: Rect { left: length(1.0), right: length(1.0), top: length(1.0), bottom: length(1.0) },
            aspect_ratio: Some(4.0),
            ..Default::default()
        };
        let item = taffy.new_leaf(item).unwrap();
        let column = Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            size: Size { width: length(505.59375), height: auto() },
            ..Default::default()
        };
        let column = taffy.new_with_children(column, &[item]).unwrap();
        let wide = taffy.new_leaf(Style { aspect_ratio: Some(16.0 / 9.0), ..Default::default() }).unwrap();
        let block = Style {
            display: Display::Block,
            size: Size { width: length(568.796875), height: auto() },
            ..Default::default()
        };
        let block = taffy.new_with_children(block, &[wide]).unwrap();
        let root =
            taffy.new_with_children(Style { display: Display::Block, ..Default::default() }, &[column, block]).unwrap();
        assert_eq!(sizes(&mut taffy, root, &[item, wide]), [(505.59375, 127.890625), (568.796875, 319.9375)]);
    }

    /// A size that is exactly a whole layout unit stays one, though the ratio is a single-precision float: 70px at
    /// `aspect-ratio: 16 / 7` is 30.625px high (the `f32` quotient 30.624998px would truncate to 30.609375px), and
    /// 27px at `21 / 9` is 63px wide (62.999996px, 62.984375px), as Blink's integer `MulDiv` gives them.
    #[test]
    fn a_whole_layout_unit_through_an_inexact_ratio_is_not_cut() {
        let mut taffy: TaffyTree<LayoutFloat> = TaffyTree::new();
        let wide = ratio_box(70.0, 16.0 / 7.0, Style::default());
        let wide = taffy.new_leaf(wide).unwrap();
        let tall = Style {
            display: Display::Block,
            size: Size { width: auto(), height: length(27.0) },
            aspect_ratio: Some(21.0 / 9.0),
            ..Default::default()
        };
        let tall = taffy.new_leaf(tall).unwrap();
        let block = Style {
            display: Display::Block,
            size: Size { width: length(1000.0), height: auto() },
            ..Default::default()
        };
        let root = taffy.new_with_children(block, &[wide, tall]).unwrap();
        assert_eq!(sizes(&mut taffy, root, &[wide, tall]), [(70.0, 30.625), (63.0, 27.0)]);
    }

    // VIPER-PATCH(aspect-ratio-limits): a minimum or maximum size goes through the ratio into the ratio-dependent
    // axis only.

    /// `width: 200px; aspect-ratio: 4; min-height: 80px` is 200 × 80 (upstream 320px wide), and `width: 400px;
    /// aspect-ratio: 1; max-height: 90px` 400 × 90 (upstream 90px wide), as children and as roots, leaves and
    /// containers; `height: 20px; aspect-ratio: 4; min-height: 30px`, whose height determines its width, is still
    /// 120 × 30.
    #[test]
    fn a_minimum_or_maximum_height_does_not_change_a_definite_width() {
        let floor = ratio_box(
            200.0,
            4.0,
            Style { min_size: Size { width: auto(), height: length(80.0) }, ..Default::default() },
        );
        let capped = ratio_box(
            400.0,
            1.0,
            Style { max_size: Size { width: auto(), height: length(90.0) }, ..Default::default() },
        );
        let from_height = Style {
            display: Display::Block,
            size: Size { width: auto(), height: length(20.0) },
            min_size: Size { width: auto(), height: length(30.0) },
            aspect_ratio: Some(4.0),
            ..Default::default()
        };
        let sizes = block_sizes(&[floor, capped, from_height], 0.0);
        assert_eq!(sizes, [[(200.0, 80.0); 4], [(400.0, 90.0); 4], [(120.0, 30.0); 4]]);
        // With both sizes `auto` a limit still goes either way: `max-height: 20px; aspect-ratio: 2` narrows the
        // stretched child to 40px, as Chrome does (upstream's fixture `block_aspect_ratio_fill_max_width`).
        let narrowed = Style {
            display: Display::Block,
            max_size: Size { width: auto(), height: length(20.0) },
            aspect_ratio: Some(2.0),
            ..Default::default()
        };
        let [narrowed] = block_sizes(&[narrowed], 0.0)[..] else { panic!() };
        assert_eq!(narrowed[..2], [(40.0, 20.0); 2]);
    }

    /// The border-box size of a leaf with `style` (and `aspect-ratio: 2`) laid out in a `container` 140 × 240px.
    fn in_container(container: Style, style: Style) -> (LayoutFloat, LayoutFloat) {
        let mut taffy: TaffyTree<LayoutFloat> = TaffyTree::new();
        let leaf = taffy.new_leaf_with_context(Style { aspect_ratio: Some(2.0), ..style }, 0.0).unwrap();
        let container = Style { size: Size { width: length(140.0), height: length(240.0) }, ..container };
        let root = taffy.new_with_children(container, &[leaf]).unwrap();
        sizes(&mut taffy, root, &[leaf])[0]
    }

    // VIPER-PATCH(aspect-ratio-limits): an absolutely positioned box and a flex item keep their own limits when both
    // their sizes are definite (a grid item's are checked in Viper, where its measured leaf is an image).

    /// `width: 100%; height: 100%; max-width: 100%` at `aspect-ratio: 2` in a 140 × 240 box is 140 × 240 positioned
    /// (upstream 140 × 70, the maximum width through the ratio capping the height), and
    /// `width: 70px; height: 50px; min-height: 120px` is 70 × 120 positioned and as a flex item (upstream 240 × 120),
    /// as Chrome 158 lays out such images. With `height: auto` the maximum width still gives the height through the
    /// ratio (140 × 70), and a positioned box whose width comes from its insets is still narrowed by its maximum
    /// height (`max-height: 50px` gives 100 × 50, as WPT's `css-sizing/aspect-ratio/abspos-021` expects).
    #[test]
    fn a_box_of_definite_size_keeps_its_own_limits_positioned_and_as_a_flex_item() {
        let positioned = Style { position: Position::Relative, ..Default::default() };
        let flex = Style { display: Display::Flex, ..Default::default() };
        let full = Style {
            size: Size { width: percent(1.0), height: percent(1.0) },
            max_size: Size { width: percent(1.0), height: auto() },
            ..Default::default()
        };
        let floored = Style {
            size: Size { width: length(70.0), height: length(50.0) },
            min_size: Size { width: auto(), height: length(120.0) },
            ..Default::default()
        };
        let absolute = |style: &Style| Style { position: Position::Absolute, ..style.clone() };
        assert_eq!(in_container(positioned.clone(), absolute(&full)), (140.0, 240.0));
        assert_eq!(in_container(positioned.clone(), absolute(&floored)), (70.0, 120.0));
        assert_eq!(in_container(flex, floored), (70.0, 120.0));
        let auto_height = Style { size: Size { width: percent(1.0), height: auto() }, ..full };
        assert_eq!(in_container(positioned.clone(), absolute(&auto_height)), (140.0, 70.0));
        let inset = Style {
            position: Position::Absolute,
            inset: Rect { left: length(0.0), right: length(0.0), top: length(0.0), bottom: auto() },
            max_size: Size { width: auto(), height: length(50.0) },
            ..Default::default()
        };
        assert_eq!(in_container(positioned, inset), (100.0, 50.0));
    }

    // VIPER-PATCH(grid-compressible-inline-only): a replaced grid item's percentage width keeps its column's minimum
    // at zero once its rows are sized.

    /// A replaced `width: 100%; height: 100%` item at `aspect-ratio: 16 / 9`, alone in a 140 × 240 grid with one
    /// `auto` column and row, is 140 × 240 with a percentage `min-height`, `max-height` or `min-width` or none, as
    /// Chrome 158 lays out such an image (upstream 426.67px wide: once the row was sized, the column rerun took the
    /// item's height through its ratio as the column's minimum). After `aspect-ratio-limits` was extended (#6470),
    /// a page of 44 such boxes matched Chrome while the same box alone in its grid did not; this test lays each
    /// one out alone.
    #[test]
    fn a_replaced_grid_items_percentage_width_keeps_its_columns_minimum_after_the_rows() {
        let grid = Style { display: Display::Grid, ..Default::default() };
        let full = Style {
            item_is_replaced: true,
            size: Size { width: percent(1.0), height: percent(1.0) },
            ..Default::default()
        };
        for (min_size, max_size) in [
            (Size { width: auto(), height: auto() }, Size { width: auto(), height: auto() }),
            (Size { width: auto(), height: percent(1.0) }, Size { width: auto(), height: auto() }),
            (Size { width: auto(), height: auto() }, Size { width: auto(), height: percent(1.0) }),
            (Size { width: percent(1.0), height: auto() }, Size { width: auto(), height: auto() }),
        ] {
            let item = Style { min_size, max_size, ..full.clone() };
            let mut taffy: TaffyTree<LayoutFloat> = TaffyTree::new();
            let leaf = taffy.new_leaf_with_context(Style { aspect_ratio: Some(16.0 / 9.0), ..item }, 0.0).unwrap();
            let container = Style { size: Size { width: length(140.0), height: length(240.0) }, ..grid.clone() };
            let root = taffy.new_with_children(container, &[leaf]).unwrap();
            assert_eq!(sizes(&mut taffy, root, &[leaf])[0], (140.0, 240.0), "{min_size:?} {max_size:?}");
        }
    }

    // VIPER-PATCH(aspect-ratio-content-minimum): a height through the ratio floors the content's where the box's
    // automatic minimum height is content-based.

    /// A 150px-wide `aspect-ratio: 3` box is 50px high, and grows to content 154px high (upstream 50px), as a leaf
    /// and as a block container, a child or the root; `min-height: 0` or `overflow: hidden` keep it at 50px, a
    /// `max-height` of 100px caps its content's height, and content 20px high leaves it at 50px.
    #[test]
    fn a_ratio_box_grows_to_its_content_unless_its_minimum_is_set_or_it_clips() {
        let plain = ratio_box(150.0, 3.0, Style::default());
        let zero = ratio_box(
            150.0,
            3.0,
            Style { min_size: Size { width: auto(), height: length(0.0) }, ..Default::default() },
        );
        let hidden = ratio_box(
            150.0,
            3.0,
            Style { overflow: Point { x: Overflow::Hidden, y: Overflow::Hidden }, ..Default::default() },
        );
        let capped = ratio_box(
            150.0,
            3.0,
            Style { max_size: Size { width: auto(), height: length(100.0) }, ..Default::default() },
        );
        let tall = block_sizes(&[plain.clone(), zero, hidden, capped], 154.0);
        assert_eq!(tall, [[(150.0, 154.0); 4], [(150.0, 50.0); 4], [(150.0, 50.0); 4], [(150.0, 100.0); 4]]);
        assert_eq!(block_sizes(&[plain], 20.0), [[(150.0, 50.0); 4]]);
        // A maximum height transferred from `max-width` caps the ratio's height, not the content's: a stretched
        // `max-width: 40px; aspect-ratio: 2` child with content 60px high is 40 × 60, as in Chrome (upstream's
        // fixture `block_aspect_ratio_fill_max_height`).
        let narrow = Style {
            display: Display::Block,
            max_size: Size { width: length(40.0), height: auto() },
            aspect_ratio: Some(2.0),
            ..Default::default()
        };
        let [narrow] = block_sizes(&[narrow], 60.0)[..] else { panic!() };
        assert_eq!(narrow[..2], [(40.0, 60.0); 2]);
    }

    /// A `content-box` box with 10px of padding and a 5px border and `aspect-ratio: 3 / 2`, 180px wide or
    /// stretched to 210px, has a 180 × 120 content box: 210 × 150 (stretched, upstream divided the border box:
    /// 140px high).
    #[test]
    fn a_content_box_ratio_box_is_sized_through_its_content_box() {
        let edges =
            |value: f32| Rect { left: length(value), right: length(value), top: length(value), bottom: length(value) };
        let style = Style {
            display: Display::Block,
            box_sizing: BoxSizing::ContentBox,
            padding: edges(10.0),
            border: edges(5.0),
            aspect_ratio: Some(1.5),
            ..Default::default()
        };
        let fixed = Style { size: Size { width: length(180.0), height: auto() }, ..style.clone() };
        let [fixed] = block_sizes(&[fixed], 0.0)[..] else { panic!() };
        assert_eq!(fixed, [(210.0, 150.0); 4]);
        let mut taffy: TaffyTree<LayoutFloat> = TaffyTree::new();
        let leaf = taffy.new_leaf(style.clone()).unwrap();
        let inner = taffy.new_leaf(Style::default()).unwrap();
        let container = taffy.new_with_children(style, &[inner]).unwrap();
        let block = Style {
            display: Display::Block,
            size: Size { width: length(210.0), height: auto() },
            ..Default::default()
        };
        let root = taffy.new_with_children(block, &[leaf, container]).unwrap();
        assert_eq!(sizes(&mut taffy, root, &[leaf, container]), [(210.0, 150.0); 2]);
    }

    /// In a row aligned to the start, a flex item `width: 150px; aspect-ratio: 3` with content 54px high is 54px
    /// high (upstream 50px), and 50px with `min-height: 0`; so is its line.
    #[test]
    fn a_flex_items_content_floors_its_ratio_height_from_a_definite_width() {
        let item = |min_height: LengthPercentageAuto| {
            let mut taffy: TaffyTree<LayoutFloat> = TaffyTree::new();
            let style = ratio_box(
                150.0,
                3.0,
                Style { min_size: Size { width: auto(), height: min_height }, ..Default::default() },
            );
            let leaf = taffy.new_leaf_with_context(style, 54.0).unwrap();
            let row = Style {
                display: Display::Flex,
                align_items: AlignItems::FLEX_START,
                size: Size { width: length(400.0), height: auto() },
                ..Default::default()
            };
            let root = taffy.new_with_children(row, &[leaf]).unwrap();
            sizes(&mut taffy, root, &[leaf, root])
        };
        assert_eq!(item(auto()), [(150.0, 54.0), (400.0, 54.0)]);
        assert_eq!(item(length(0.0)), [(150.0, 50.0), (400.0, 50.0)]);
    }
}

// VIPER-PATCH(grid-first-baseline-own): a grid container whose first row shares no baseline takes its first item's
// own first baseline (CSS Grid 2's "Grid Container Baselines", step 3), not the item's bottom edge.

/// A row aligning a grid holding `item` with a one-line block beside it on their first baselines; the grid has
/// `padding_top`. Returns the `(y, height)` of the grid, the block beside it and the row.
fn grid_beside_a_line(taffy: &mut TaffyTree<()>, item: NodeId, padding_top: f32) -> Vec<(LayoutFloat, LayoutFloat)> {
    let padding = Rect { left: zero(), right: zero(), top: length(padding_top), bottom: zero() };
    let grid = taffy.new_with_children(Style { display: Display::Grid, padding, ..Default::default() }, &[item]);
    let grid = grid.unwrap();
    let beside = paragraph(taffy, 1, 0.0, None);
    let row = Style { display: Display::Flex, align_items: AlignItems::BASELINE, ..Default::default() };
    let root = taffy.new_with_children(row, &[grid, beside]).unwrap();
    heights(taffy, root, &[grid, beside, root])
}

/// A grid holding a two-line block has that block's first baseline, 16px down, so the one-line block beside it
/// stays at the top (upstream: the block's bottom edge, 40px down, which put the line 24px down); with 6px of
/// padding on top the baseline is 22px down and the line 6px down (upstream 30px).
#[test]
fn a_grid_takes_its_first_items_own_first_baseline() {
    for (padding_top, line) in [(0.0, 0.0), (6.0, 6.0)] {
        let mut taffy: TaffyTree<()> = TaffyTree::new();
        let two = paragraph(&mut taffy, 2, 0.0, None);
        let row = grid_beside_a_line(&mut taffy, two, padding_top);
        let grid = 40.0 + LayoutFloat::from(padding_top);
        assert_eq!(row, [(0.0, grid), (line, 20.0), (0.0, grid)]);
    }
}

/// An item without a baseline, a 30px leaf, still has one synthesized from its bottom edge: the line beside the
/// grid is 30 - 16 = 14px down. A scroll container's own first baseline is clamped to its border box: a 10px-high
/// block that clips its line, whose baseline is 16px down, has its baseline at its bottom, 10px down, so the grid
/// is 6px down.
#[test]
fn a_grids_first_item_without_a_baseline_or_scrolling_keeps_its_border_box() {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    let leaf = taffy.new_leaf(Style { size: Size { width: length(10.0), height: length(30.0) }, ..Default::default() });
    let row = grid_beside_a_line(&mut taffy, leaf.unwrap(), 0.0);
    assert_eq!(row, [(0.0, 30.0), (14.0, 20.0), (0.0, 34.0)]);
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    let line = text_line(&mut taffy);
    let clips = Style {
        display: Display::Block,
        overflow: Point { x: Overflow::Hidden, y: Overflow::Hidden },
        size: Size { width: auto(), height: length(10.0) },
        ..Default::default()
    };
    let clips = taffy.new_with_children(clips, &[line]).unwrap();
    let row = grid_beside_a_line(&mut taffy, clips, 0.0);
    assert_eq!(row, [(6.0, 10.0), (0.0, 20.0), (0.0, 20.0)]);
}

// VIPER-PATCH(flex-replaced-containing-width): a replaced item of a row with a definite inner main size is
// measured, for its flex base size and its automatic minimum, with that size as its containing block's width.

/// Lays out `children` beside a 1:2 replaced leaf with a ratio and no natural size, in a row of style `row`, under
/// `available`. The leaf fills its containing block's width when that width is definite, else it is 0 wide, as a
/// viewBox-only SVG image is. Returns the leaf's, the children's and the row's `(width, height)`.
fn beside_a_ratio_only_leaf(
    leaf: Style,
    row: Style,
    children: &[Style],
    available: Size<AvailableSpace>,
) -> Vec<(LayoutFloat, LayoutFloat)> {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    let leaf = taffy.new_leaf(leaf).unwrap();
    let mut items = vec![leaf];
    items.extend(children.iter().map(|style| taffy.new_leaf(style.clone()).unwrap()));
    let root = taffy.new_with_children(row, &items).unwrap();
    taffy
        .compute_layout_with_measure(root, available, move |inputs, node, _, style| {
            compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.0,
                |known, _| {
                    if node != leaf {
                        return Size { width: known.width.unwrap_or(0.0), height: known.height.unwrap_or(0.0) };
                    }
                    let width = known.width.or(inputs.parent_size.width).unwrap_or(0.0);
                    Size { width, height: known.height.unwrap_or(2.0 * width) }
                },
            )
        })
        .unwrap();
    items.iter().chain([&root]).map(|node| taffy.layout(*node).unwrap().size).map(|s| (s.width, s.height)).collect()
}

fn ratio_only_leaf(replaced: bool) -> Style {
    Style { item_is_replaced: replaced, aspect_ratio: Some(0.5), ..Default::default() }
}

fn row_of(width: Dimension, direction: FlexDirection) -> Style {
    Style {
        display: Display::Flex,
        flex_direction: direction,
        size: Size { width, height: auto() },
        ..Default::default()
    }
}

/// In a 300px row the replaced leaf is 300 × 600, its flex base size and its automatic minimum both the row's width,
/// so a 100px item beside it that does not shrink leaves it 300 wide and the line overflows; one that shrinks goes
/// to 0 (upstream: the leaf saw no containing block and was 0 × 0, then 200 × 400 beside the first).
#[test]
fn a_replaced_row_item_is_measured_in_the_rows_definite_width() {
    let row = row_of(length(300.0), FlexDirection::Row);
    let beside = |shrink: f32| Style {
        flex_shrink: shrink,
        size: Size { width: length(100.0), height: length(5.0) },
        ..Default::default()
    };
    let max = Size::MAX_CONTENT;
    assert_eq!(
        beside_a_ratio_only_leaf(ratio_only_leaf(true), row.clone(), &[], max),
        [(300.0, 600.0), (300.0, 600.0)]
    );
    let rows = [(0.0, (100.0, 5.0)), (1.0, (0.0, 5.0))];
    for (shrink, size) in rows {
        let laid = beside_a_ratio_only_leaf(ratio_only_leaf(true), row.clone(), &[beside(shrink)], max);
        assert_eq!(laid, [(300.0, 600.0), size, (300.0, 600.0)], "{shrink}");
    }
}

/// The row's width reaches no other item, a column's items, nor a row sized from its content: a non-replaced leaf, a
/// replaced leaf in a 300px column (its stretched width is its own) and one in a row as wide as its content keep
/// upstream's sizes.
#[test]
fn only_a_replaced_item_of_a_definite_row_gets_its_width() {
    let max = Size::MAX_CONTENT;
    let row = row_of(length(300.0), FlexDirection::Row);
    assert_eq!(beside_a_ratio_only_leaf(ratio_only_leaf(false), row, &[], max), [(0.0, 0.0), (300.0, 0.0)]);
    let column = row_of(length(300.0), FlexDirection::Column);
    assert_eq!(beside_a_ratio_only_leaf(ratio_only_leaf(true), column, &[], max), [(300.0, 600.0), (300.0, 600.0)]);
    let content = row_of(auto(), FlexDirection::Row);
    assert_eq!(beside_a_ratio_only_leaf(ratio_only_leaf(true), content, &[], max), [(0.0, 0.0), (0.0, 0.0)]);
}

// VIPER-PATCH(grid-size-rerun-columns): a grid whose width is measured re-sizes its columns once its rows are sized
// (CSS Grid 2 section 12.1, step 3), when an item's min-content contribution can read its rows.

/// A 104:27 leaf with no natural size and `height: 100%` (a viewBox-only SVG image), alone in a grid of style `grid`
/// that is the only item of a flex row, so the grid's width is measured. The leaf's height comes from its grid area
/// when that is definite, its width from the ratio; it is 0 × 0 otherwise. Returns the leaf's and the grid's
/// `(width, height)`.
fn ratio_leaf_in_a_measured_grid(grid: Style) -> Vec<(LayoutFloat, LayoutFloat)> {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    taffy.disable_rounding();
    let leaf = Style {
        item_is_replaced: true,
        aspect_ratio: Some(104.0 / 27.0),
        size: Size { width: auto(), height: percent(1.0) },
        ..Default::default()
    };
    let leaf = taffy.new_leaf(leaf).unwrap();
    let grid = taffy.new_with_children(Style { display: Display::Grid, ..grid }, &[leaf]).unwrap();
    let row = taffy.new_with_children(Style { display: Display::Flex, ..Default::default() }, &[grid]).unwrap();
    taffy
        .compute_layout_with_measure(row, Size::MAX_CONTENT, |inputs, _, _, style| {
            compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.0,
                |known, _| Size { width: known.width.unwrap_or(0.0), height: known.height.unwrap_or(0.0) },
            )
        })
        .unwrap();
    [leaf, grid].iter().map(|node| taffy.layout(*node).unwrap().size).map(|s| (s.width, s.height)).collect()
}

fn centred_grid(height: Dimension, rows: Vec<GridTemplateComponent<String>>) -> Style {
    Style {
        align_items: AlignItems::CENTER,
        justify_items: AlignItems::CENTER,
        size: Size { width: auto(), height },
        grid_template_rows: rows,
        ..Default::default()
    }
}

/// In a 26px grid with one `auto` row the row stretches to 26px, the leaf's height resolves against it, and the
/// columns sized again take the leaf's width through its ratio, 26 × 104 / 27 (upstream: the measured grid kept the
/// first pass's 0-wide column). So does a `1fr` row.
#[test]
fn a_measured_grid_sizes_its_columns_again_after_its_rows() {
    let width = 26.0 * (104.0_f32 / 27.0);
    let width = LayoutFloat::from(width);
    for rows in [vec![], vec![fr(1.0)]] {
        let laid = ratio_leaf_in_a_measured_grid(centred_grid(length(26.0), rows));
        assert!((laid[0].0 - width).abs() < 0.01 && (laid[1].0 - width).abs() < 0.01, "{laid:?}");
        assert_eq!((laid[0].1, laid[1].1), (26.0, 26.0));
    }
}

/// Without a definite height, or with a `min-content` row that does not stretch, the rows give the leaf no height,
/// so the grid stays 0 wide, as upstream.
#[test]
fn a_measured_grid_without_a_row_height_keeps_its_columns() {
    let no_height = ratio_leaf_in_a_measured_grid(centred_grid(auto(), vec![]));
    assert_eq!(no_height, [(0.0, 0.0), (0.0, 0.0)]);
    let min_content = ratio_leaf_in_a_measured_grid(centred_grid(length(26.0), vec![min_content()]));
    assert_eq!(min_content, [(0.0, 0.0), (0.0, 26.0)]);
}

// VIPER-PATCH(grid-compressible-inline-only): a replaced item's indefinite percentage height does not compress its
// content-based minimum in the block axis.

/// A 300px grid, 26px high, centring a 104:27 replaced leaf at `height: 100%` that fills its column's width, with
/// one row of `rows`. Returns the leaf's and the grid's `(width, height)`.
fn ratio_leaf_in_a_300px_grid(rows: Vec<GridTemplateComponent<String>>) -> Vec<(LayoutFloat, LayoutFloat)> {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    taffy.disable_rounding();
    let leaf = Style {
        item_is_replaced: true,
        aspect_ratio: Some(104.0 / 27.0),
        size: Size { width: auto(), height: percent(1.0) },
        ..Default::default()
    };
    let leaf = taffy.new_leaf(leaf).unwrap();
    let grid = Style { size: Size { width: length(300.0), height: length(26.0) }, ..centred_grid(auto(), rows) };
    let grid = taffy.new_with_children(Style { display: Display::Grid, ..grid }, &[leaf]).unwrap();
    taffy
        .compute_layout_with_measure(grid, Size::MAX_CONTENT, |inputs, _, _, style| {
            compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.0,
                |known, available| {
                    let fill = inputs.parent_size.width.and(available.width.into_option());
                    let width = known.width.or(fill).unwrap_or(0.0);
                    Size { width, height: known.height.unwrap_or(width * 27.0 / 104.0) }
                },
            )
        })
        .unwrap();
    [leaf, grid].iter().map(|node| taffy.layout(*node).unwrap().size).map(|s| (s.width, s.height)).collect()
}

/// The leaf fills the 300px column, so its content height is 300 × 27 / 104. With an `auto` row that is the row's
/// minimum too, and the leaf's 100% height resolves against it (upstream: the minimum was 0, the row stretched to
/// 26px and the leaf was 100.14 × 26). A `min-content` row, which never stretched, is the same both ways.
#[test]
fn a_replaced_grid_items_percentage_height_keeps_its_rows_minimum() {
    let height = 300.0 * 27.0 / 104.0;
    for rows in [vec![], vec![min_content()]] {
        let laid = ratio_leaf_in_a_300px_grid(rows);
        assert!((laid[0].1 - height).abs() < 0.01 && (laid[0].0 - 300.0).abs() < 0.1, "{laid:?}");
        assert_eq!(laid[1], (300.0, 26.0));
    }
}

// VIPER-PATCH(flex-basis-own-cross-limits): a flex item's base size is measured within its own cross-axis limits,
// never within ones transferred from its main-axis limits through its aspect ratio.

/// Lays out a 500 × 50 replaced leaf of style `image` (its natural size, 10:1, its width through the ratio from a
/// known height) beside a `width × 5` item, in a 300px row. Returns both widths.
fn beside_a_natural_size_leaf(image: Style, width: f32) -> [LayoutFloat; 2] {
    let laid = natural_size_leaf_in(row_of(length(300.0), FlexDirection::Row), image, width, Size::MAX_CONTENT);
    [laid[0], laid[1]]
}

/// The same leaf beside a `width × 5` item in a row of style `row`, laid out under `available`. Returns the leaf's,
/// the item's and the row's widths.
fn natural_size_leaf_in(row: Style, image: Style, width: f32, available: Size<AvailableSpace>) -> [LayoutFloat; 3] {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    taffy.disable_rounding();
    let image = Style { item_is_replaced: true, aspect_ratio: Some(10.0), ..image };
    let leaf = taffy.new_leaf(image).unwrap();
    let beside = Style { size: Size { width: length(width), height: length(5.0) }, ..Default::default() };
    let beside = taffy.new_leaf(beside).unwrap();
    let root = taffy.new_with_children(row, &[leaf, beside]).unwrap();
    taffy
        .compute_layout_with_measure(root, available, move |inputs, node, _, style| {
            compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.0,
                |known, _| match (node == leaf, known.width, known.height) {
                    (false, width, height) => Size { width: width.unwrap_or(0.0), height: height.unwrap_or(0.0) },
                    (true, Some(width), height) => Size { width, height: height.unwrap_or(width / 10.0) },
                    (true, None, Some(height)) => Size { width: height * 10.0, height },
                    (true, None, None) => Size { width: 500.0, height: 50.0 },
                },
            )
        })
        .unwrap();
    [leaf, beside, root].map(|node| taffy.layout(node).unwrap().size.width)
}

/// With `min-width: 0` and a maximum width of 150, the image's flex base size is its natural 500, so it shrinks to
/// its maximum and freezes, and a 250px item beside it takes the other 150 (Chrome 158: 150 and 150). Upstream
/// measured the base size with the maximum's height through the ratio, 15, as its stretched height, which gave a
/// base size of 150 and widths of 112.5 and 187.5.
#[test]
fn a_flex_base_size_ignores_a_main_maximum_through_the_ratio() {
    let capped = Style {
        min_size: Size { width: length(0.0), height: auto() },
        max_size: Size { width: length(150.0), height: auto() },
        ..Default::default()
    };
    assert_eq!(beside_a_natural_size_leaf(capped.clone(), 250.0), [150.0, 150.0]);
    // A maximum of 300 (`max-width: 100%`) beside a 100px item: 250 and 50, upstream 225 and 75.
    let full = Style { max_size: Size { width: length(300.0), height: auto() }, ..capped };
    assert_eq!(beside_a_natural_size_leaf(full, 100.0), [250.0, 50.0]);
}

/// A row whose width comes from its items (a float's or an inline flex box's, here under a definite 1000px available
/// width) sums their flex base sizes within their maximums, as their hypothetical main sizes are: the image with a
/// maximum width of 150 beside a 250px item makes the row 400 wide, as in Chrome 158 (a float's flex box), not 750 (its
/// base size of 500); beside a 50px item, 200 (an `inline-flex`'s), not 550.
#[test]
fn a_content_sized_rows_width_takes_its_items_maximums() {
    let capped = Style {
        min_size: Size { width: length(0.0), height: auto() },
        max_size: Size { width: length(150.0), height: auto() },
        ..Default::default()
    };
    let available = Size { width: AvailableSpace::Definite(1000.0), height: AvailableSpace::MaxContent };
    let laid = natural_size_leaf_in(row_of(auto(), FlexDirection::Row), capped.clone(), 250.0, available);
    assert_eq!(laid, [150.0, 250.0, 400.0]);
    let laid = natural_size_leaf_in(row_of(auto(), FlexDirection::Row), capped, 50.0, available);
    assert_eq!(laid, [150.0, 50.0, 200.0]);
}

// The three patches of LAYOUT-REPLACED-TRANSFERRED-MAX-1: a replaced item's limits reach its intrinsic contributions
// through its ratio.

/// Lays out a 100 × 100 replaced leaf, 1:1, at `max-height: 50%` with the extra style `leaf`, as the only child of a
/// box of style `container`, itself the only item of a flex row, so the box's width is measured. The leaf's measure
/// is a canvas's: its natural size, its height capped at half its containing block's definite height, its width
/// through the ratio. Returns the leaf's and the box's `(width, height)`.
fn half_height_canvas_in(container: Style, leaf: Style) -> Vec<(LayoutFloat, LayoutFloat)> {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    taffy.disable_rounding();
    let leaf = Style {
        item_is_replaced: true,
        aspect_ratio: Some(1.0),
        max_size: Size { width: auto(), height: percent(0.5) },
        ..leaf
    };
    let leaf = taffy.new_leaf(leaf).unwrap();
    let container = taffy.new_with_children(container, &[leaf]).unwrap();
    let row = taffy.new_with_children(row_of(auto(), FlexDirection::Row), &[container]).unwrap();
    taffy
        .compute_layout_with_measure(row, Size::MAX_CONTENT, |inputs, _, _, style| {
            compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.0,
                |known, _| {
                    let cap = inputs.parent_size.height.map_or(100.0, |height| height * 0.5);
                    let side = known.width.or(known.height).unwrap_or(LayoutFloat::min(100.0, cap));
                    Size { width: known.width.unwrap_or(side), height: known.height.unwrap_or(side) }
                },
            )
        })
        .unwrap();
    [leaf, container].iter().map(|node| taffy.layout(*node).unwrap().size).map(|s| (s.width, s.height)).collect()
}

fn grid_of(height: Dimension) -> Style {
    Style { display: Display::Grid, size: Size { width: auto(), height }, ..Default::default() }
}

// VIPER-PATCH(grid-size-rerun-unstretched): a measured grid's columns sized again (step 3) have no definite width to
// stretch into.

/// The row is the canvas's natural 100px; its 50% maximum then gives 50 × 50, and the measured grid's column, sized
/// again, is 50 wide (Chrome 158: grid 50 × 100). Upstream stretched the re-sized column into the first pass's 100px.
#[test]
fn a_measured_grids_columns_sized_again_do_not_stretch() {
    assert_eq!(half_height_canvas_in(grid_of(auto()), Style::default()), [(50.0, 50.0), (50.0, 100.0)]);
}

// VIPER-PATCH(grid-transferred-min-not-specified): a minimum transferred through the ratio is not the axis's
// specified minimum.

/// With `min-width: 0`, the canvas's row keeps its content-based minimum, its natural 100px, so the canvas is
/// 50 × 50 in a 26px grid (Chrome 158). Upstream took the 0 through the ratio as a minimum height, the row stretched
/// to the grid's 26px and the canvas was 13 × 13. Without `min-width` it is 50 × 50 both ways.
#[test]
fn a_transferred_minimum_is_not_a_specified_minimum() {
    let zero = Style { min_size: Size { width: length(0.0), height: auto() }, ..Default::default() };
    for leaf in [zero, Style::default()] {
        assert_eq!(half_height_canvas_in(grid_of(length(26.0)), leaf), [(50.0, 50.0), (50.0, 26.0)]);
    }
}

// VIPER-PATCH(block-intrinsic-percent-height): a block's children's percentage heights resolve against its definite
// height while its width is measured.

/// The canvas of [`half_height_canvas_in`] in a block of height `height` in a left float, in a 300px block: the
/// float's width is the block's measured width. Returns the canvas's and the block's `(width, height)`.
fn half_height_canvas_in_a_float(height: Dimension) -> Vec<(LayoutFloat, LayoutFloat)> {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    taffy.disable_rounding();
    let leaf = Style {
        item_is_replaced: true,
        aspect_ratio: Some(1.0),
        max_size: Size { width: auto(), height: percent(0.5) },
        ..Default::default()
    };
    let leaf = taffy.new_leaf(leaf).unwrap();
    let block = Style { display: Display::Block, size: Size { width: auto(), height }, ..Default::default() };
    let block = taffy.new_with_children(block, &[leaf]).unwrap();
    let float = Style { display: Display::Block, float: taffy::style::Float::Left, ..Default::default() };
    let float = taffy.new_with_children(float, &[block]).unwrap();
    let root =
        Style { display: Display::Block, size: Size { width: length(300.0), height: auto() }, ..Default::default() };
    let root = taffy.new_with_children(root, &[float]).unwrap();
    taffy
        .compute_layout_with_measure(root, Size::MAX_CONTENT, |inputs, _, _, style| {
            compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.0,
                |known, _| {
                    let cap = inputs.parent_size.height.map_or(100.0, |height| height * 0.5);
                    let side = known.width.or(known.height).unwrap_or(LayoutFloat::min(100.0, cap));
                    Size { width: known.width.unwrap_or(side), height: known.height.unwrap_or(side) }
                },
            )
        })
        .unwrap();
    [leaf, block].iter().map(|node| taffy.layout(*node).unwrap().size).map(|s| (s.width, s.height)).collect()
}

/// A float around a block 80px high holding the canvas is 40px wide: the canvas's maximum is 40px (Chrome 158: 40 ×
/// 80; upstream: 100, its natural width, with the canvas 40 × 40 inside). A block with no height (the cyclic case)
/// leaves it unresolved, so the float is the natural 100 wide and the canvas 100 × 100, both ways.
#[test]
fn a_blocks_measured_width_reads_its_childrens_percentage_heights() {
    assert_eq!(half_height_canvas_in_a_float(length(80.0)), [(40.0, 40.0), (40.0, 80.0)]);
    assert_eq!(half_height_canvas_in_a_float(auto()), [(100.0, 100.0), (100.0, 100.0)]);
}

// VIPER-PATCH(flex-definite-cross-own-limits): a definite cross size is clamped by the item's own cross-axis limits,
// never by ones transferred through its ratio.

/// A 500 × 50 replaced leaf (10:1) at `height: 50px; max-width: 150px` alone in a 300px row: its width through the
/// ratio, 500, is clamped to 150, and its definite height stays 50 (Chrome 158: 150 × 50). Upstream clamped the height
/// by the maximum width through the ratio, 15. At `height: auto` the transferred maximum applies: 150 × 15 both ways.
#[test]
fn a_definite_cross_size_ignores_a_transferred_maximum() {
    let sized = |height: Dimension| {
        let mut taffy: TaffyTree<()> = TaffyTree::new();
        taffy.disable_rounding();
        let image = Style {
            item_is_replaced: true,
            aspect_ratio: Some(10.0),
            align_self: Some(AlignSelf::FLEX_START),
            size: Size { width: auto(), height },
            max_size: Size { width: length(150.0), height: auto() },
            ..Default::default()
        };
        let leaf = taffy.new_leaf(image).unwrap();
        let root = taffy.new_with_children(row_of(length(300.0), FlexDirection::Row), &[leaf]).unwrap();
        taffy
            .compute_layout_with_measure(root, Size::MAX_CONTENT, |inputs, _, _, style| {
                compute_leaf_layout(
                    inputs,
                    style,
                    |_, _| 0.0,
                    |known, _| match (known.width, known.height) {
                        (Some(width), height) => Size { width, height: height.unwrap_or(width / 10.0) },
                        (None, Some(height)) => Size { width: height * 10.0, height },
                        (None, None) => Size { width: 500.0, height: 50.0 },
                    },
                )
            })
            .unwrap();
        let size = taffy.layout(leaf).unwrap().size;
        (size.width, size.height)
    };
    assert_eq!(sized(length(50.0)), (150.0, 50.0));
    assert_eq!(sized(auto()), (150.0, 15.0));
}

// VIPER-PATCH(float-relative-offset): a relatively positioned float is moved by its offset once it is placed (CSS 2
// §9.4.3), as Chrome 158 does; the floats, content and clearance after it see it unmoved. Upstream ignored the offset.
mod float_relative_offset {
    use taffy::prelude::*;
    use taffy::style::{Clear, Direction, Float};
    use taffy::{LayoutFloat, Overflow, Point};

    type Boxed = (LayoutFloat, LayoutFloat, LayoutFloat, LayoutFloat);

    /// A 50 × 50 float to `side`, relatively positioned with `inset`.
    fn float(side: Float, inset: Rect<LengthPercentageAuto>) -> Style {
        Style {
            display: Display::Block,
            float: side,
            position: Position::Relative,
            inset,
            size: Size { width: length(50.0), height: length(50.0) },
            ..Default::default()
        }
    }

    /// `left`, `right` and `top`, with `bottom: auto`.
    fn inset(
        left: LengthPercentageAuto,
        right: LengthPercentageAuto,
        top: LengthPercentageAuto,
    ) -> Rect<LengthPercentageAuto> {
        Rect { left, right, top, bottom: auto() }
    }

    /// A 300px block (`direction`, `height`) holding the float `first`, a plain 50 × 50 left float, a flow root 10px
    /// tall and a cleared block 10px tall. Returns the four border boxes (x, y, w, h) and the block's scrollable
    /// overflow bottom.
    fn laid_out(first: Style, direction: Direction, height: Dimension) -> ([Boxed; 4], LayoutFloat) {
        let mut taffy: TaffyTree<()> = TaffyTree::new();
        taffy.disable_rounding();
        let unset = inset(auto(), auto(), auto());
        let plain = Style { position: Position::Static, ..float(Float::Left, unset) };
        let ten = Size { width: auto(), height: length(10.0) };
        let root_box = Style { display: Display::FlowRoot, size: ten, ..Default::default() };
        let cleared = Style { display: Display::Block, clear: Clear::Both, size: ten, ..Default::default() };
        let nodes = [first, plain, root_box, cleared].map(|style| taffy.new_leaf(style).unwrap());
        let root = Style {
            display: Display::Block,
            direction,
            overflow: Point { x: Overflow::Scroll, y: Overflow::Scroll },
            scrollbar_width: 0.0,
            size: Size { width: length(300.0), height },
            ..Default::default()
        };
        let root = taffy.new_with_children(root, &nodes).unwrap();
        taffy.compute_layout(root, Size::MAX_CONTENT).unwrap();
        let rect = |node: NodeId| {
            let layout = taffy.layout(node).unwrap();
            (layout.location.x, layout.location.y, layout.size.width, layout.size.height)
        };
        (nodes.map(rect), taffy.layout(root).unwrap().scrollable_overflow_rect.bottom)
    }

    /// `top: 20px; left: 10px` moves the float to (10, 20). The second float still starts at x 50, the flow root
    /// beside both at x 100, and the cleared block at y 50: none moves. Upstream left the float at (0, 0).
    #[test]
    fn a_relative_float_moves_and_what_follows_stays() {
        let first = float(Float::Left, inset(length(10.0), auto(), length(20.0)));
        let (boxes, bottom) = laid_out(first, Direction::Ltr, auto());
        let moved = (10.0, 20.0, 50.0, 50.0);
        assert_eq!(boxes, [moved, (50.0, 0.0, 50.0, 50.0), (100.0, 0.0, 200.0, 10.0), (0.0, 50.0, 300.0, 10.0)]);
        assert_eq!(bottom, 70.0);
    }

    /// With `left` and `right` both set, `left` wins in a left-to-right block and `right` in a right-to-left one; with
    /// `top` and `bottom` both set, `top` wins; `bottom` alone moves the float up.
    #[test]
    fn left_wins_in_ltr_right_in_rtl_and_top_over_bottom() {
        let both = Rect { left: length(10.0), right: length(40.0), top: length(5.0), bottom: length(7.0) };
        let ([ltr, ..], _) = laid_out(float(Float::Left, both), Direction::Ltr, auto());
        assert_eq!((ltr.0, ltr.1), (10.0, 5.0));
        let ([rtl, ..], _) = laid_out(float(Float::Right, both), Direction::Rtl, auto());
        assert_eq!((rtl.0, rtl.1), (210.0, 5.0));
        let bottom = Rect { left: auto(), right: auto(), top: auto(), bottom: length(30.0) };
        let ([up, ..], _) = laid_out(float(Float::Left, bottom), Direction::Ltr, auto());
        assert_eq!((up.0, up.1), (0.0, -30.0));
    }

    /// Percentages resolve against the containing block: `top: 50%` of a 400px block is 200 and `left: 10%` of its
    /// 300px width is 30; with an auto height the vertical percentage counts as `auto`, as an in-flow box's does.
    #[test]
    fn percentages_resolve_against_the_containing_block() {
        let first = || float(Float::Left, inset(percent(0.1), auto(), percent(0.5)));
        let ([definite, ..], _) = laid_out(first(), Direction::Ltr, length(400.0));
        assert_eq!((definite.0, definite.1), (30.0, 200.0));
        let ([indefinite, ..], _) = laid_out(first(), Direction::Ltr, auto());
        assert_eq!((indefinite.0, indefinite.1), (30.0, 0.0));
    }

    /// The scroller's scrollable overflow follows the moved float: `top: 400px` in a 100px scroller reaches 450.
    #[test]
    fn the_scrollable_overflow_follows_the_moved_float() {
        let first = float(Float::Left, inset(auto(), auto(), length(400.0)));
        let (_, bottom) = laid_out(first, Direction::Ltr, length(100.0));
        assert_eq!(bottom, 450.0);
    }
}

// VIPER-PATCH(stretch-fallback-unsafe): `stretch` (and `normal`, which behaves as it) falls back to plain
// `flex-start` when the lines overflow, while `space-between` keeps its safe fallback.
mod stretch_fallback_unsafe {
    use super::*;

    /// A 100px square wrap-reverse container in `direction` holding a 150px square and a 30px square, each on its
    /// own line (180px of lines, 80px too many), with `align_content`; the two items' `(x, y)`.
    fn wrap_reverse_lines(direction: FlexDirection, align_content: AlignContent) -> [(LayoutFloat, LayoutFloat); 2] {
        let square = |side: f32| Style {
            flex_grow: 0.0,
            flex_shrink: 0.0,
            size: Size { width: length(side), height: length(side) },
            ..Default::default()
        };
        let container = Style {
            flex_direction: direction,
            flex_wrap: FlexWrap::WrapReverse,
            align_content,
            size: Size { width: length(100.0), height: length(100.0) },
            ..Default::default()
        };
        let boxes = flex_boxes(container, &[square(150.0), square(30.0)]);
        [(boxes[0].0, boxes[0].1), (boxes[1].0, boxes[1].1)]
    }

    /// The lines pack from the cross end and overflow toward the cross start, as Chrome 158's do (a row's
    /// scrollTop reaches -80): the 150px line's far edge meets the container's at 100.
    #[test]
    fn overflowing_wrap_reverse_lines_overflow_toward_the_cross_start() {
        for align in [AlignContent::NORMAL, AlignContent::STRETCH] {
            assert_eq!(wrap_reverse_lines(FlexDirection::Row, align), [(0.0, -50.0), (0.0, -80.0)]);
            assert_eq!(wrap_reverse_lines(FlexDirection::Column, align), [(-50.0, 0.0), (-80.0, 0.0)]);
        }
    }

    /// `space-between`'s fallback stays safe: the overflowing lines start at the container's start edge.
    #[test]
    fn space_between_keeps_its_safe_fallback() {
        let lines = wrap_reverse_lines(FlexDirection::Row, AlignContent::SPACE_BETWEEN);
        assert_eq!(lines, [(0.0, 30.0), (0.0, 0.0)]);
    }
}

// VIPER-PATCH(justify-stretch-flex-start): an explicit `justify-content: stretch` behaves as `flex-start`, also in a
// reversed container.
mod justify_stretch_flex_start {
    use super::*;

    /// Two 30px items in a 100px `direction` container with `justify_content`; the two items' main positions.
    fn items(direction: FlexDirection, justify_content: JustifyContent) -> [LayoutFloat; 2] {
        let item =
            Style { flex_shrink: 0.0, size: Size { width: length(30.0), height: length(30.0) }, ..Default::default() };
        let container = Style {
            flex_direction: direction,
            justify_content,
            size: Size { width: length(100.0), height: length(100.0) },
            ..Default::default()
        };
        let boxes = flex_boxes(container, &[item.clone(), item]);
        if matches!(direction, FlexDirection::Row | FlexDirection::RowReverse) {
            [boxes[0].0, boxes[1].0]
        } else {
            [boxes[0].1, boxes[1].1]
        }
    }

    /// A reversed row or column packs `stretch` items at its main end, as `flex-start` does (Chrome 158: 70 and 40);
    /// a forward one at its start.
    #[test]
    fn a_stretch_justified_reversed_container_packs_at_its_main_end() {
        for direction in [FlexDirection::RowReverse, FlexDirection::ColumnReverse] {
            assert_eq!(items(direction, JustifyContent::STRETCH), [70.0, 40.0]);
            assert_eq!(items(direction, JustifyContent::STRETCH), items(direction, JustifyContent::FLEX_START));
        }
        assert_eq!(items(FlexDirection::Row, JustifyContent::STRETCH), [0.0, 30.0]);
    }
}
