//! This module is a partial implementation of the CSS Grid Level 1 specification
//! <https://www.w3.org/TR/css-grid-1>
// VIPER-PATCH(size-containment): the shared containment code.
use crate::compute::common::containment::size_contained_inputs;
use crate::geometry::{AbsoluteAxis, AbstractAxis, InBothAbsAxis};
use crate::geometry::{Line, Point, Rect, Size};
use crate::style::{AlignContent, AlignItems, AvailableSpace, Contain, ContainingBlockClaims, Overflow};
use crate::tree::{
    AxisStaticPosition, Baselines, Layout, LayoutInput, LayoutOutput, LayoutPartialTreeExt, NodeId, OofCandidate,
    OofCandidates, OofPositioningArea, RunMode, SizingMode,
};
use crate::util::debug::debug_log;
use crate::util::sys::{f32_max, f32_min, GridTrackVec, Vec};
use crate::util::MaybeMath;
use crate::util::{MaybeResolve, ResolveOrZero};
use crate::{
    style_helpers::*, BoxGenerationMode, BoxSizing, CoreStyle, Direction, GridContainerStyle, GridItemStyle,
    LayoutGridContainer, RequestedAxis,
};
use alignment::{align_and_position_item, align_tracks};
use explicit_grid::{compute_explicit_grid_size_in_axis, initialize_grid_tracks, AutoRepeatStrategy};
use implicit_grid::compute_grid_size_estimate;
use placement::{place_grid_items, ItemPlacement};
// VIPER-PATCH(subgrid-placement): the parent's view of its subgrid items.
use subgrid::SubgridItem;
use track_sizing::{
    determine_if_item_crosses_flexible_or_intrinsic_tracks, resolve_item_track_indexes, track_sizing_algorithm,
};
use types::{CellOccupancyMatrix, GridAreasMap, GridTrack, NamedLineResolver};

use crate::sys::{DefaultCheapStr, String};
use crate::{CheapCloneStr, GridAreaAxis, GridPlacement};
use core::ops::Range;
use types::{GridItem, GridTrackKind, TrackCounts};

pub(crate) use types::{GridCoordinate, GridLine, OriginZeroLine, MAX_GRID_TRACKS, MAX_OZ_LINE, MIN_OZ_LINE};

pub use types::{GridLineNames, GridLineNamesIter};
// VIPER-PATCH(subgrid-placement): the tracks a parent grid gives a subgrid.
pub use subgrid::{SubgridAxis, SubgridTracks};
// VIPER-PATCH(layout-float-alias): the alias.
use crate::LayoutFloat;

mod alignment;
mod explicit_grid;
mod implicit_grid;
mod placement;
// VIPER-PATCH(subgrid-placement): the module.
mod subgrid;
mod track_sizing;
mod types;
mod util;
/// The grid container's resolved box, size constraints, alignment styles and available space,
/// computed once from the container's style and the layout inputs before the grid is laid out
#[derive(Clone, Copy)]
struct GridContainerConstants {
    /// The container's `direction` style
    direction: Direction,
    /// The container's `contain` style
    contain: Contain,
    /// Which positioning schemes the container is a containing block for
    containing_block_claims: ContainingBlockClaims,
    /// The container's resolved padding
    // VIPER-PATCH(layout-float-alias): the alias.
    padding: Rect<LayoutFloat>,
    /// The container's resolved border
    // VIPER-PATCH(layout-float-alias): the alias.
    border: Rect<LayoutFloat>,
    /// The sum of padding and border in each axis
    // VIPER-PATCH(layout-float-alias): the alias.
    padding_border_size: Size<LayoutFloat>,
    /// The container's border-box min size, if definite
    // VIPER-PATCH(layout-float-alias): the alias.
    min_size: Size<Option<LayoutFloat>>,
    /// The container's border-box max size, if definite
    // VIPER-PATCH(layout-float-alias): the alias.
    max_size: Size<Option<LayoutFloat>>,
    /// The container's border-box preferred size, if definite
    // VIPER-PATCH(layout-float-alias): the alias.
    preferred_size: Size<Option<LayoutFloat>>,
    /// The space reserved for scrollbars in each axis
    // VIPER-PATCH(layout-float-alias): the alias.
    scrollbar_gutter: Point<LayoutFloat>,
    /// Whether the container's overflow makes it a scroll container
    #[cfg(feature = "content_size")]
    is_scroll_container: bool,
    /// Padding, border and scrollbar gutter combined
    // VIPER-PATCH(layout-float-alias): the alias.
    content_box_inset: Rect<LayoutFloat>,
    /// The container's `align-content` style
    align_content: AlignContent,
    /// The container's `justify-content` style
    justify_content: AlignContent,
    /// The container's `align-items` style
    align_items: AlignItems,
    /// The container's `justify-items` style
    justify_items: AlignItems,
    /// The space available to size the grid tracks in each axis
    available_grid_space: Size<AvailableSpace>,
    /// The container's border-box size, if definite
    // VIPER-PATCH(layout-float-alias): the alias.
    outer_node_size: Size<Option<LayoutFloat>>,
    /// The container's content-box min size, if definite
    // VIPER-PATCH(layout-float-alias): the alias.
    inner_min_size: Size<Option<LayoutFloat>>,
    /// The container's content-box max size, if definite
    // VIPER-PATCH(layout-float-alias): the alias.
    inner_max_size: Size<Option<LayoutFloat>>,
    /// The container's content-box size, if definite
    // VIPER-PATCH(layout-float-alias): the alias.
    inner_node_size: Size<Option<LayoutFloat>>,
}

/// Resolve the grid container's style against the layout inputs (step 1 of `compute_grid_layout`)
fn compute_container_constants<Tree: LayoutGridContainer>(
    tree: &Tree,
    style: &Tree::GridContainerStyle<'_>,
    inputs: LayoutInput,
) -> GridContainerConstants {
    let LayoutInput { known_dimensions, parent_size, available_space, .. } = inputs;

    let direction = style.direction();
    let contain = style.contain();
    let containing_block_claims = style.is_containing_block();

    // 1. Compute "available grid space"
    // https://www.w3.org/TR/css-grid-1/#available-grid-space
    let aspect_ratio = style.aspect_ratio();
    let padding = style.padding().resolve_or_zero(parent_size.width, |val, basis| tree.calc(val, basis));
    let border = style.border().resolve_or_zero(parent_size.width, |val, basis| tree.calc(val, basis));
    let padding_border = padding + border;
    let padding_border_size = padding_border.sum_axes();
    let box_sizing_adjustment =
        if style.box_sizing() == BoxSizing::ContentBox { padding_border_size } else { Size::ZERO };

    let min_size = style
        .min_size()
        .maybe_resolve(parent_size, |val, basis| tree.calc(val, basis))
        .maybe_apply_aspect_ratio(aspect_ratio)
        .maybe_add(box_sizing_adjustment);
    let max_size = style
        .max_size()
        .maybe_resolve(parent_size, |val, basis| tree.calc(val, basis))
        .maybe_apply_aspect_ratio(aspect_ratio)
        .maybe_add(box_sizing_adjustment);
    let preferred_size = if inputs.sizing_mode == SizingMode::InherentSize {
        style
            .size()
            .maybe_resolve(parent_size, |val, basis| tree.calc(val, basis))
            .maybe_apply_aspect_ratio(style.aspect_ratio())
            .maybe_add(box_sizing_adjustment)
    } else {
        Size::NONE
    };

    // Scrollbar gutters are reserved when the `overflow` property is set to `Overflow::Scroll`.
    // However, the axis are switched (transposed) because a node that scrolls vertically needs
    // *horizontal* space to be reserved for a scrollbar
    let scrollbar_gutter = style.overflow().transpose().map(|overflow| match overflow {
        // VIPER-PATCH(layout-f64): the scrollbar width, a style value, widened.
        Overflow::Scroll => LayoutFloat::from(style.scrollbar_width()),
        _ => 0.0,
    });
    #[cfg(feature = "content_size")]
    let is_scroll_container = {
        let overflow = style.overflow();
        overflow.x.is_scroll_container() || overflow.y.is_scroll_container()
    };
    let mut content_box_inset = padding_border;
    content_box_inset.bottom += scrollbar_gutter.y;

    match direction {
        Direction::Ltr => content_box_inset.right += scrollbar_gutter.x,
        Direction::Rtl => content_box_inset.left += scrollbar_gutter.x,
    };

    // `normal` behaves as `stretch` for grid containers
    let align_content = style.grid_align_content(AbstractAxis::Block);
    let justify_content = style.grid_align_content(AbstractAxis::Inline);
    let align_items = style.align_items();
    let justify_items = style.justify_items();
    let constrained_available_space = known_dimensions
        .or(preferred_size)
        .map(|size| size.map(AvailableSpace::Definite))
        .unwrap_or(available_space)
        .maybe_clamp(min_size, max_size)
        .maybe_max(padding_border_size);

    let available_grid_space = Size {
        width: constrained_available_space
            .width
            .map_definite_value(|space| space - content_box_inset.horizontal_axis_sum()),
        height: constrained_available_space
            .height
            .map_definite_value(|space| space - content_box_inset.vertical_axis_sum()),
    };

    let outer_node_size =
        known_dimensions.or(preferred_size).maybe_clamp(min_size, max_size).maybe_max(padding_border_size);

    // The track sizing algorithm operates on the grid container's content box, so the min/max sizes
    // (which are border-box sizes) need converting to content-box sizes before being passed to it
    let inner_min_size = min_size.maybe_sub(content_box_inset.sum_axes());
    let inner_max_size = max_size.maybe_sub(content_box_inset.sum_axes());
    let inner_node_size = Size {
        width: outer_node_size.width.map(|space| space - content_box_inset.horizontal_axis_sum()),
        height: outer_node_size.height.map(|space| space - content_box_inset.vertical_axis_sum()),
    };

    GridContainerConstants {
        direction,
        contain,
        containing_block_claims,
        padding,
        border,
        padding_border_size,
        min_size,
        max_size,
        preferred_size,
        scrollbar_gutter,
        #[cfg(feature = "content_size")]
        is_scroll_container,
        content_box_inset,
        align_content,
        justify_content,
        align_items,
        justify_items,
        available_grid_space,
        outer_node_size,
        inner_min_size,
        inner_max_size,
        inner_node_size,
    }
}

/// Grid layout algorithm
/// This consists of a few phases:
///   - Resolving the explicit grid
///   - Placing items (which also resolves the implicit grid)
///   - Track (row/column) sizing
///   - Alignment & Final item placement
pub fn compute_grid_layout<Tree: LayoutGridContainer>(
    tree: &mut Tree,
    node: NodeId,
    inputs: LayoutInput,
) -> LayoutOutput {
    // VIPER-PATCH(size-containment): a size-contained grid container is sized as if it had no items (its
    // explicit tracks still size it), then lays them out in that size.
    let contain = tree.get_grid_container_style(node).contain();
    // VIPER-PATCH(subgrid-sizing): no request for a subgrid's items.
    let inputs = size_contained_inputs(contain, inputs, |inputs| grid_layout(tree, node, inputs, true, None));
    grid_layout(tree, node, inputs, false, None)
}

/// The grid algorithm, after containment; `as_if_empty` lays the box out without its items
// VIPER-PATCH(subgrid-sizing): `collect`.
///
/// `collect` hands a subgrid's items to its parent grid instead of laying them out.
// VIPER-PATCH(size-containment): the grid algorithm, after containment.
fn grid_layout<Tree: LayoutGridContainer>(
    tree: &mut Tree,
    node: NodeId,
    inputs: LayoutInput,
    as_if_empty: bool,
    // VIPER-PATCH(subgrid-sizing): the request.
    collect: Option<&mut subgrid::Collect<Tree::CustomIdent>>,
) -> LayoutOutput {
    let LayoutInput { known_dimensions, run_mode, .. } = inputs;

    let style = tree.get_grid_container_style(node);
    let constants = compute_container_constants(tree, &style, inputs);
    let GridContainerConstants {
        direction,
        contain,
        containing_block_claims,
        padding,
        border,
        padding_border_size,
        min_size,
        max_size,
        preferred_size,
        scrollbar_gutter,
        #[cfg(feature = "content_size")]
        is_scroll_container,
        content_box_inset,
        align_content,
        justify_content,
        align_items,
        justify_items,
        available_grid_space,
        outer_node_size,
        inner_min_size,
        inner_max_size,
        mut inner_node_size,
    } = constants;

    // Note: we avoid accessing the grid rows/columns methods more than once as this can
    // cause an expensive-ish computation
    let grid_template_columns = style.grid_template_columns();
    let grid_template_rows = style.grid_template_rows();
    let grid_auto_columns = style.grid_auto_columns();
    let grid_auto_rows = style.grid_auto_rows();
    // VIPER-PATCH(subgrid-placement): the parent's tracks of the subgridded axes, when a parent gave them.
    // VIPER-PATCH(subgrid-sizing): or their stand-ins when the parent asks for the items.
    let given = match &collect {
        Some(collect) => collect.given.clone(),
        None => subgrid::given(tree.subgrid_tracks(node)),
    };

    debug_log!("parent_size", dbg:inputs.parent_size);
    debug_log!("outer_node_size", dbg:outer_node_size);
    debug_log!("inner_node_size", dbg:inner_node_size);

    // Short-circuit layout if the container's size is fully determined by the container's size and the run mode
    // is ComputeSize (and thus the container's size is all that we're interested in)
    if run_mode == RunMode::ComputeSize {
        if let Size { width: Some(width), height: Some(height) } = outer_node_size {
            return LayoutOutput::from_outer_size(Size { width, height });
        }

        // We can also short-circuit if the width is known and only the width has been requested.
        if inputs.axis == RequestedAxis::Horizontal {
            if let Some(width) = outer_node_size.width {
                return LayoutOutput::from_outer_size(Size { width, height: 0.0 });
            }
        }
    }

    // 2. Resolve the explicit grid

    // This is very similar to the inner_node_size except if the inner_node_size is not definite but the node
    // has a min- or max- size style then that will be used in it's place.
    let auto_fit_container_size = outer_node_size
        .or(max_size)
        .or(min_size)
        .maybe_clamp(min_size, max_size)
        .maybe_max(padding_border_size)
        .maybe_sub(content_box_inset.sum_axes());

    // If the grid container has a definite size or max size in the relevant axis:
    //   - then the number of repetitions is the largest possible positive integer that does not cause the grid to overflow the content
    //     box of its grid container.
    // Otherwise, if the grid container has a definite min size in the relevant axis:
    //   - then the number of repetitions is the smallest possible positive integer that fulfills that minimum requirement
    // Otherwise, the specified track list repeats only once.
    let auto_repeat_fit_strategy = outer_node_size.or(max_size).map(|val| match val {
        Some(_) => AutoRepeatStrategy::MaxRepetitionsThatDoNotOverflow,
        None => AutoRepeatStrategy::MinRepetitionsThatDoOverflow,
    });

    // Compute the number of rows and columns in the explicit grid *template*
    // (explicit tracks from grid_areas are computed separately below)
    let (col_auto_repetition_count, grid_template_col_count) = compute_explicit_grid_size_in_axis(
        &style,
        auto_fit_container_size.width,
        auto_repeat_fit_strategy.width,
        |val, basis| tree.calc(val, basis),
        AbsoluteAxis::Horizontal,
    );
    let (row_auto_repetition_count, grid_template_row_count) = compute_explicit_grid_size_in_axis(
        &style,
        auto_fit_container_size.height,
        auto_repeat_fit_strategy.height,
        |val, basis| tree.calc(val, basis),
        AbsoluteAxis::Vertical,
    );
    // VIPER-PATCH(subgrid-placement): a subgridded axis's explicit tracks are the parent's it spans.
    let (col_auto_repetition_count, grid_template_col_count) =
        subgrid::explicit_counts(&given.horizontal, (col_auto_repetition_count, grid_template_col_count));
    let (row_auto_repetition_count, grid_template_row_count) =
        subgrid::explicit_counts(&given.vertical, (row_auto_repetition_count, grid_template_row_count));

    // type CustomIdent<'a> = <<Tree as LayoutPartialTree>::CoreContainerStyle<'_> as CoreStyle>::CustomIdent;
    let mut name_resolver = NamedLineResolver::new(&style, col_auto_repetition_count, row_auto_repetition_count);

    // Clamp the explicit grid to MAX_GRID_TRACKS tracks in each axis
    // https://www.w3.org/TR/css-grid-1/#overlarge-grids
    let explicit_col_count = grid_template_col_count.max(name_resolver.area_column_count()).min(MAX_GRID_TRACKS);
    let explicit_row_count = grid_template_row_count.max(name_resolver.area_row_count()).min(MAX_GRID_TRACKS);
    // VIPER-PATCH(subgrid-placement): whatever the subgrid's own areas.
    let explicit_col_count = if given.horizontal.is_some() { grid_template_col_count } else { explicit_col_count };
    let explicit_row_count = if given.vertical.is_some() { grid_template_row_count } else { explicit_row_count };

    name_resolver.set_explicit_column_count(explicit_col_count);
    name_resolver.set_explicit_row_count(explicit_row_count);
    // VIPER-PATCH(subgrid-placement): a subgridded axis's lines take the parent's names too.
    if let Some(axis) = &given.horizontal {
        name_resolver.add_line_names(AbsoluteAxis::Horizontal, &axis.line_names);
    }
    if let Some(axis) = &given.vertical {
        name_resolver.add_line_names(AbsoluteAxis::Vertical, &axis.line_names);
    }

    // Build the per-line names of the explicit grid from the name resolver's collected pairs
    let mut detailed_column_line_names = name_resolver.detailed_line_names(AbsoluteAxis::Horizontal);
    let mut detailed_row_line_names = name_resolver.detailed_line_names(AbsoluteAxis::Vertical);

    // 3. Create the grid items (in document order) and resolve the named lines in their `grid-row`/`grid-column` styles
    // Absolutely positioned children do not take part in grid placement and do not create implicit tracks,
    // so they are excluded here. Each child's style is read and its named lines resolved exactly once; the
    // results drive both the grid size estimate and item placement below.
    // VIPER-PATCH(size-containment): none when sized as if empty.
    let child_count = if as_if_empty { 0 } else { tree.child_count(node) };
    let mut items: Vec<GridItem> = Vec::with_capacity(child_count);
    let mut placements: Vec<ItemPlacement> = Vec::with_capacity(child_count);
    // VIPER-PATCH(subgrid-placement): the items that are subgrids: index, subgridded axes, reversed columns.
    let mut subgrid_axes: Vec<(usize, InBothAbsAxis<bool>, bool)> = Vec::new();
    // VIPER-PATCH(size-containment): no child when sized as if empty.
    for (index, child_node) in tree.child_ids(node).enumerate().take(child_count) {
        let child_style = tree.get_grid_child_style(child_node);
        if child_style.box_generation_mode() == BoxGenerationMode::None || child_style.position().is_out_of_flow() {
            continue;
        }
        placements.push(InBothAbsAxis {
            horizontal: name_resolver
                .resolve_column_names(&child_style.grid_column())
                .into_origin_zero(explicit_col_count),
            vertical: name_resolver.resolve_row_names(&child_style.grid_row()).into_origin_zero(explicit_row_count),
        });
        // VIPER-PATCH(subgrid-placement): the items that are subgrids.
        let item_style = tree.get_grid_container_style(child_node);
        let axes = InBothAbsAxis {
            horizontal: item_style.grid_template_subgrid(AbsoluteAxis::Horizontal),
            vertical: item_style.grid_template_subgrid(AbsoluteAxis::Vertical),
        };
        if axes.horizontal || axes.vertical {
            subgrid_axes.push((items.len(), axes, axes.horizontal && item_style.direction() != direction));
        }
        drop(item_style);
        items.push(GridItem::new_with_style_and_order(
            child_node,
            child_style,
            align_items,
            justify_items,
            index as u16,
        ));
    }

    // 4. Implicit Grid: Estimate Track Counts
    // Estimate the number of rows and columns in the implicit grid (= the entire grid)
    // This is necessary as part of placement. Doing it early here is a perf optimisation to reduce allocations.
    let (est_col_counts, est_row_counts) =
        compute_grid_size_estimate(explicit_col_count, explicit_row_count, &placements);

    // 5. Grid Item Placement
    // Match items (children) to a definite grid position (row start/end and column start/end position)
    let mut cell_occupancy_matrix = CellOccupancyMatrix::with_track_counts(est_col_counts, est_row_counts);
    // `items` is in document order from here on (placement only fills in each item's grid area). The track
    // sizing and baseline passes sort references to the items rather than the items themselves.
    place_grid_items(&mut cell_occupancy_matrix, &mut items, &placements, style.grid_auto_flow());

    // Extract track counts from previous step (auto-placement can expand the number of tracks)
    let final_col_counts = *cell_occupancy_matrix.track_counts(AbsoluteAxis::Horizontal);
    let final_row_counts = *cell_occupancy_matrix.track_counts(AbsoluteAxis::Vertical);
    // VIPER-PATCH(subgrid-placement): a subgridded axis has no implicit tracks.
    let mut final_counts = InBothAbsAxis { horizontal: final_col_counts, vertical: final_row_counts };
    subgrid::clamp_items(&given, &mut items, &mut final_counts);
    let InBothAbsAxis { horizontal: final_col_counts, vertical: final_row_counts } = final_counts;
    // VIPER-PATCH(subgrid-placement): the names of the lines the subgrid items span.
    // VIPER-PATCH(subgrid-own-tracks): mutable, for where their items are collected.
    let mut subgrids: Vec<SubgridItem<_>> = subgrid_axes
        .into_iter()
        .map(|(index, axes, reversed)| SubgridItem::new(index, &items[index], axes, reversed, &name_resolver))
        .collect();
    // VIPER-PATCH(subgrid-sizing): the gaps, and the edges, the container's subgrid items and its own items see.
    let gap_normal = style.gap_normal();
    let gap = style.gap().resolve_or_zero(inner_node_size, |val, basis| tree.calc(val, basis));
    let own_gap = InBothAbsAxis {
        horizontal: subgrid::effective_gap(&given.horizontal, gap_normal.width, gap.width),
        vertical: subgrid::effective_gap(&given.vertical, gap_normal.height, gap.height),
    };
    let margin = style.margin().resolve_or_zero(inputs.parent_size.width, |val, basis| tree.calc(val, basis));
    let insets = subgrid::insets(margin + content_box_inset, direction.is_rtl());
    // 5. Initialize Tracks
    // Initialize (explicit and implicit) grid tracks (and gutters)
    // This resolves the min and max track sizing functions for all tracks and gutters
    let mut columns = GridTrackVec::new();
    let mut rows = GridTrackVec::new();
    initialize_grid_tracks(
        &mut columns,
        final_col_counts,
        &style,
        AbsoluteAxis::Horizontal,
        col_auto_repetition_count,
        |column_index| cell_occupancy_matrix.column_is_occupied(column_index),
    );
    initialize_grid_tracks(
        &mut rows,
        final_row_counts,
        &style,
        AbsoluteAxis::Vertical,
        row_auto_repetition_count,
        |row_index| cell_occupancy_matrix.row_is_occupied(row_index),
    );
    // VIPER-PATCH(subgrid-placement): a subgridded axis's tracks are the parent's.
    // VIPER-PATCH(subgrid-sizing): its own gaps.
    if let Some(axis) = &given.horizontal {
        subgrid::parent_tracks(&mut columns, axis, insets.horizontal, (!gap_normal.width).then_some(gap.width));
    }
    if let Some(axis) = &given.vertical {
        subgrid::parent_tracks(&mut rows, axis, insets.vertical, (!gap_normal.height).then_some(gap.height));
    }

    // VIPER-PATCH(subgrid-sizing): a subgrid asked for its items hands them over, its subgrid items' with them.
    if let Some(collect) = collect {
        // VIPER-PATCH(subgrid-own-tracks): a subgrid of one axis whose own tracks its parent does not size measures its
        // items across its area in the other axis, which is right only when the subgrid itself is stretched there with
        // no size of its own (collect_subgrid_items checks that) and it has at most one own track there that fills the
        // area; otherwise it sizes the parent's tracks as an ordinary item.
        if collect.fallback {
            let (own, content): (&[GridTrack], AlignContent) = match (&given.horizontal, &given.vertical) {
                (None, Some(_)) => (&columns[..], justify_content),
                (Some(_), None) => (&rows[..], align_content),
                _ => (&[], AlignContent::STRETCH),
            };
            let mut own = own.iter().filter(|track| track.kind == GridTrackKind::Track);
            let fills = match (own.next(), own.next()) {
                (None, _) => true,
                (Some(track), None) => {
                    track.is_flexible()
                        || (track.max_track_sizing_function.is_auto() && content == AlignContent::STRETCH)
                }
                _ => false,
            };
            if !fills {
                collect.ordinary = true;
                return LayoutOutput::HIDDEN;
            }
        }
        drop(grid_template_rows);
        drop(grid_template_columns);
        drop(grid_auto_rows);
        drop(grid_auto_columns);
        drop(style);
        // VIPER-PATCH(subgrid-own-tracks): the own tracks it sizes, those of the axis it does not subgrid when it
        // subgrids the other only, are those of its subgrid items of one axis it sizes too.
        let handled = InBothAbsAxis {
            horizontal: given.horizontal.is_none() && given.vertical.is_some(),
            vertical: given.vertical.is_none() && given.horizontal.is_some(),
        };
        let mut nested = collect_subgrid_items(tree, &mut items, &mut subgrids, own_gap, inner_node_size, handled);
        items.append(&mut nested);
        // VIPER-PATCH(subgrid-own-tracks): its own tracks of the axis it does not subgrid, once the parent's are sized.
        if let Some(axis) = collect.own {
            if !collect.sized {
                subgrid::auto_tracks(if axis == AbstractAxis::Inline { &mut rows } else { &mut columns });
            }
            resolve_item_track_indexes(&mut items, final_col_counts, final_row_counts);
            determine_if_item_crosses_flexible_or_intrinsic_tracks(&mut items, &columns, &rows);
            let (tracks, other, alignment) = match axis {
                AbstractAxis::Inline => (&mut columns, &mut rows, (justify_content, align_content)),
                AbstractAxis::Block => (&mut rows, &mut columns, (align_content, justify_content)),
            };
            track_sizing_algorithm(
                tree,
                axis,
                inner_min_size.get(axis),
                inner_max_size.get(axis),
                alignment.0,
                alignment.1,
                available_grid_space,
                inner_node_size,
                tracks,
                other,
                &mut items,
                |track: &GridTrack, parent_size: Option<LayoutFloat>, tree: &Tree| {
                    let estimate =
                        || track.max_track_sizing_function.definite_value(parent_size, |v, b| tree.calc(v, b));
                    track.exact_size.or_else(estimate)
                },
                false,
            );
            for item in &mut items {
                let size = tracks[item.track_range_excluding_lines(axis)].iter().map(|track| track.base_size).sum();
                item.own_area.set(axis, Some(size));
            }
            let own =
                OwnTracks { axis, columns: &columns, rows: &rows, sized: collect.sized, estimate: false, gap: own_gap };
            size_own_tracks(tree, &mut items, &subgrids, &own, inner_node_size);
        }
        let half = InBothAbsAxis {
            horizontal: (own_gap.horizontal - collect.gap.horizontal) / 2.0,
            vertical: (own_gap.vertical - collect.gap.vertical) / 2.0,
        };
        subgrid::add_margins(&mut items, &given, insets, half, direction.is_rtl());
        collect.items.append(&mut items);
        return LayoutOutput::HIDDEN;
    }

    drop(grid_template_rows);
    drop(grid_template_columns);
    drop(grid_auto_rows);
    drop(grid_auto_columns);
    drop(style);

    // VIPER-PATCH(subgrid-sizing): the items of the subgrid items size the tracks of their subgridded axes in their
    // place, until the tracks are aligned.
    let item_count = items.len();
    // VIPER-PATCH(subgrid-own-tracks): and where.
    let handled = InBothAbsAxis { horizontal: true, vertical: true };
    let mut collected = collect_subgrid_items(tree, &mut items, &mut subgrids, own_gap, inner_node_size, handled);
    items.append(&mut collected);

    // 6. Track Sizing

    // Convert grid placements in origin-zero coordinates to indexes into the GridTrack (rows and columns) vectors
    // This computation is relatively trivial, but it requires the final number of negative (implicit) tracks in
    // each axis, and doing it up-front here means we don't have to keep repeating that calculation
    resolve_item_track_indexes(&mut items, final_col_counts, final_row_counts);
    // For each item, and in each axis, determine whether the item crosses any flexible (fr) tracks
    // Record this as a boolean (per-axis) on each item for later use in the track-sizing algorithm
    determine_if_item_crosses_flexible_or_intrinsic_tracks(&mut items, &columns, &rows);
    // VIPER-PATCH(subgrid-own-tracks): the own rows of the subgrids of columns, in the rows as estimated for the
    // columns (CSS Grid 2 section 12.1, step 1), for their items to size the columns in them.
    let own = OwnTracks {
        axis: AbstractAxis::Block,
        columns: &columns,
        rows: &rows,
        sized: false,
        estimate: true,
        gap: own_gap,
    };
    size_own_tracks(tree, &mut items, &subgrids, &own, inner_node_size);

    // Determine if the grid has any baseline aligned items
    // VIPER-PATCH(last-baseline): or last-baseline aligned items.
    let has_baseline_aligned_item = items
        .iter()
        .any(|item| item.participates_in_baseline_alignment() || item.participates_in_last_baseline_alignment());

    // Run track sizing algorithm for Inline axis
    track_sizing_algorithm(
        tree,
        AbstractAxis::Inline,
        inner_min_size.get(AbstractAxis::Inline),
        inner_max_size.get(AbstractAxis::Inline),
        justify_content,
        align_content,
        available_grid_space,
        inner_node_size,
        &mut columns,
        &mut rows,
        &mut items,
        // VIPER-PATCH(layout-float-alias): the alias.
        |track: &GridTrack, parent_size: Option<LayoutFloat>, tree: &Tree| {
            track.max_track_sizing_function.definite_value(parent_size, |val, basis| tree.calc(val, basis))
        },
        has_baseline_aligned_item,
    );
    // VIPER-PATCH(layout-float-alias): the alias.
    let initial_column_sum = columns.iter().map(|track| track.base_size).sum::<LayoutFloat>();
    // VIPER-PATCH(grid-size-rerun-unstretched): the width the measure was given, before the estimate below.
    let given_inner_width = inner_node_size.width;
    inner_node_size.width = inner_node_size.width.or_else(|| initial_column_sum.into());

    // If only the container's width has been requested then we can skip sizing the rows entirely (which avoids
    // measuring the height of every item), as column sizing is not re-run when only computing the container's size.
    // Note: the short-circuit above has already handled the case where the container's width is known.
    // VIPER-PATCH(grid-size-rerun-columns): CSS Grid 2 section 12.1 sizes the columns, then the rows, then the
    // columns again (step 3) when an item's min-content contribution changed with the rows' sizes. Upstream runs that
    // step only while laying the grid out, so a grid whose width is measured (a flex item's base size, a float's or an
    // inline grid's shrink-to-fit width) keeps the first pass's columns: a `height: 100%` SVG image with only a
    // `viewBox` in a 26px grid with one `auto` row adds no width there, where the step-3 columns give it the width
    // its ratio gives the stretched 26px row (100.14px for a 104:27 image, as Chrome measures it). When the width is
    // not known and an item's contribution can read its rows, the measure goes on to step 3 and returns the grid's
    // size after it.
    let size_reruns_columns = run_mode == RunMode::ComputeSize
        && outer_node_size.width.is_none()
        && items.iter().any(GridItem::inline_contribution_reads_rows);
    if run_mode == RunMode::ComputeSize && inputs.axis == RequestedAxis::Horizontal && !size_reruns_columns {
        let width = (initial_column_sum + content_box_inset.horizontal_axis_sum())
            .maybe_clamp(min_size.width, max_size.width)
            .max(padding_border_size.width);
        return LayoutOutput::from_outer_size(Size { width, height: 0.0 });
    }

    items.iter_mut().for_each(|item| item.grid_area_size_cache = None);
    // VIPER-PATCH(subgrid-own-tracks): the own columns of the subgrids of rows, in the columns just sized.
    let own = OwnTracks {
        axis: AbstractAxis::Inline,
        columns: &columns,
        rows: &rows,
        sized: false,
        estimate: false,
        gap: own_gap,
    };
    size_own_tracks(tree, &mut items, &subgrids, &own, inner_node_size);

    // Run track sizing algorithm for Block axis
    track_sizing_algorithm(
        tree,
        AbstractAxis::Block,
        inner_min_size.get(AbstractAxis::Block),
        inner_max_size.get(AbstractAxis::Block),
        align_content,
        justify_content,
        available_grid_space,
        inner_node_size,
        &mut rows,
        &mut columns,
        &mut items,
        |track: &GridTrack, _, _| Some(track.base_size),
        false, // TODO: Support baseline alignment in the vertical axis
    );
    // VIPER-PATCH(layout-float-alias): the alias.
    let initial_row_sum = rows.iter().map(|track| track.base_size).sum::<LayoutFloat>();
    // VIPER-PATCH(subgrid-own-tracks): the own rows of the subgrids of columns, in the rows just sized, for the items'
    // contributions to the columns to be checked below (CSS Grid 2 section 12.1, step 3).
    let own = OwnTracks {
        axis: AbstractAxis::Block,
        columns: &columns,
        rows: &rows,
        sized: true,
        estimate: false,
        gap: own_gap,
    };
    size_own_tracks(tree, &mut items, &subgrids, &own, inner_node_size);

    debug_log!("initial_column_sum", dbg:initial_column_sum);
    debug_log!(dbg: columns.iter().map(|track| track.base_size).collect::<Vec<_>>());
    debug_log!("initial_row_sum", dbg:initial_row_sum);
    debug_log!(dbg: rows.iter().map(|track| track.base_size).collect::<Vec<_>>());

    // 6. Compute container size
    let resolved_style_size = known_dimensions.or(preferred_size);
    let mut container_border_box = Size {
        width: resolved_style_size
            .get(AbstractAxis::Inline)
            .unwrap_or_else(|| initial_column_sum + content_box_inset.horizontal_axis_sum())
            .maybe_clamp(min_size.width, max_size.width)
            .max(padding_border_size.width),
        height: resolved_style_size
            .get(AbstractAxis::Block)
            .unwrap_or_else(|| initial_row_sum + content_box_inset.vertical_axis_sum())
            .maybe_clamp(min_size.height, max_size.height)
            .max(padding_border_size.height),
    };
    let mut container_content_box = Size {
        width: f32_max(0.0, container_border_box.width - content_box_inset.horizontal_axis_sum()),
        height: f32_max(0.0, container_border_box.height - content_box_inset.vertical_axis_sum()),
    };

    // If only the container's size has been requested
    // VIPER-PATCH(grid-size-rerun-columns): unless step 3 may change the columns.
    if run_mode == RunMode::ComputeSize && !size_reruns_columns {
        return LayoutOutput::from_outer_size(container_border_box);
    }

    // The container's size is now determined, so percentages resolve against its content box when re-running track sizing.
    // This may be a no-op if the container's size was known upfront (in which case it already equals `inner_node_size`).
    inner_node_size = container_content_box.map(Some);
    // VIPER-PATCH(grid-size-rerun-unstretched): a measured grid's width is what step 3 finds, not the first column
    // pass's sum, so the columns sized again have no definite width to stretch their `auto` tracks into (11.8): a
    // canvas at `max-height: 50%` whose row is its natural 100px gives a 50px column, which the first pass's 100px
    // would stretch back to 100px. Its rows keep their definite height, which the items' percentages read. A grid
    // with a percentage column keeps upstream's width, which those columns resolve against when sized again.
    if size_reruns_columns && !columns.iter().any(GridTrack::uses_percentage) {
        inner_node_size.width = given_inner_width;
    }

    // Column sizing must be re-run (once) if:
    //   - The grid container's width was initially indefinite and there are any columns with percentage track sizing functions
    //   - Any grid item crossing an intrinsically sized track's min content contribution width has changed
    // TODO: Only rerun sizing for tracks that actually require it rather than for all tracks if any need it.
    let mut rerun_column_sizing;
    let mut intrinsic_column_contribution_changed = false;

    let has_percentage_column = columns.iter().any(|track| track.uses_percentage());
    let has_percentage_row = rows.iter().any(|track| track.uses_percentage());
    let parent_width_indefinite = outer_node_size.width.is_none();
    rerun_column_sizing = parent_width_indefinite && has_percentage_column;

    if !rerun_column_sizing {
        // Note: every item must be visited (no short-circuiting) as the closure updates each item's caches
        intrinsic_column_contribution_changed =
            items.iter_mut().filter(|item| item.crosses_intrinsic_column).fold(false, |any_changed, item| {
                let grid_area_size = item.grid_area_size(
                    AbstractAxis::Inline,
                    &columns,
                    &rows,
                    inner_node_size,
                    |track: &GridTrack, _| Some(track.base_size),
                    &|val, basis| tree.calc(val, basis),
                );
                let available_space = grid_area_size.with(AbstractAxis::Inline, None);
                let new_min_content_contribution =
                    item.min_content_contribution(AbstractAxis::Inline, tree, grid_area_size, available_space);

                let has_changed = Some(new_min_content_contribution) != item.min_content_contribution_cache.width;

                item.grid_area_size_cache = Some(grid_area_size);
                item.min_content_contribution_cache.width = Some(new_min_content_contribution);
                item.max_content_contribution_cache.width = None;
                item.minimum_contribution_cache.width = None;

                any_changed | has_changed
            });
        rerun_column_sizing = intrinsic_column_contribution_changed;
    } else {
        // Clear intrinsic width caches
        items.iter_mut().for_each(|item| {
            item.grid_area_size_cache = None;
            item.min_content_contribution_cache.width = None;
            item.max_content_contribution_cache.width = None;
            item.minimum_contribution_cache.width = None;
        });
    }

    // Row sizing must be re-run (once) if:
    //   - The grid container's height was initially indefinite and there are any rows with percentage track sizing functions
    //   - Column sizing was re-run and any grid item crossing an intrinsically sized track's min content contribution height has changed
    // TODO: Only rerun sizing for tracks that actually require it rather than for all tracks if any need it.
    let parent_height_indefinite = outer_node_size.height.is_none();
    let mut rerun_row_sizing = parent_height_indefinite && has_percentage_row;
    let mut intrinsic_row_contribution_changed = false;

    if rerun_row_sizing {
        // Clear intrinsic height caches
        items.iter_mut().for_each(|item| {
            item.grid_area_size_cache = None;
            item.min_content_contribution_cache.height = None;
            item.max_content_contribution_cache.height = None;
            item.minimum_contribution_cache.height = None;
        });
    }

    if rerun_column_sizing {
        // Re-run track sizing algorithm for Inline axis
        track_sizing_algorithm(
            tree,
            AbstractAxis::Inline,
            inner_min_size.get(AbstractAxis::Inline),
            inner_max_size.get(AbstractAxis::Inline),
            justify_content,
            align_content,
            available_grid_space,
            inner_node_size,
            &mut columns,
            &mut rows,
            &mut items,
            |track: &GridTrack, _, _| Some(track.base_size),
            has_baseline_aligned_item,
        );
        // VIPER-PATCH(subgrid-own-tracks): the own columns of the subgrids of rows again, in the columns re-sized.
        let own = OwnTracks {
            axis: AbstractAxis::Inline,
            columns: &columns,
            rows: &rows,
            sized: true,
            estimate: false,
            gap: own_gap,
        };
        size_own_tracks(tree, &mut items, &subgrids, &own, inner_node_size);

        // The column widths may have changed, so the items' intrinsic height contributions need to be recomputed
        // (unless row sizing is being re-run anyway, in which case the caches have already been cleared).
        if !rerun_row_sizing {
            // Note: every item must be visited (no short-circuiting) as the closure updates each item's caches
            intrinsic_row_contribution_changed =
                items.iter_mut().filter(|item| item.crosses_intrinsic_row).fold(false, |any_changed, item| {
                    let grid_area_size = item.grid_area_size(
                        AbstractAxis::Block,
                        &rows,
                        &columns,
                        inner_node_size,
                        |track: &GridTrack, _| Some(track.base_size),
                        &|val, basis| tree.calc(val, basis),
                    );
                    let available_space = grid_area_size.with(AbstractAxis::Block, None);
                    let new_min_content_contribution =
                        item.min_content_contribution(AbstractAxis::Block, tree, grid_area_size, available_space);

                    let has_changed = Some(new_min_content_contribution) != item.min_content_contribution_cache.height;

                    item.grid_area_size_cache = Some(grid_area_size);
                    item.min_content_contribution_cache.height = Some(new_min_content_contribution);
                    item.max_content_contribution_cache.height = None;
                    item.minimum_contribution_cache.height = None;

                    any_changed | has_changed
                });
            rerun_row_sizing = intrinsic_row_contribution_changed;
        }
    }

    if rerun_row_sizing {
        // Re-run track sizing algorithm for Block axis
        track_sizing_algorithm(
            tree,
            AbstractAxis::Block,
            inner_min_size.get(AbstractAxis::Block),
            inner_max_size.get(AbstractAxis::Block),
            align_content,
            justify_content,
            available_grid_space,
            inner_node_size,
            &mut rows,
            &mut columns,
            &mut items,
            |track: &GridTrack, _, _| Some(track.base_size),
            false, // TODO: Support baseline alignment in the vertical axis
        );
    }

    if (intrinsic_column_contribution_changed && !has_percentage_column)
        || (intrinsic_row_contribution_changed && !has_percentage_row)
    {
        // VIPER-PATCH(layout-float-alias): the alias.
        let final_column_sum = columns.iter().map(|track| track.base_size).sum::<LayoutFloat>();
        let final_row_sum = rows.iter().map(|track| track.base_size).sum::<LayoutFloat>();

        if intrinsic_column_contribution_changed && !has_percentage_column {
            container_border_box.width = resolved_style_size
                .get(AbstractAxis::Inline)
                .unwrap_or_else(|| final_column_sum + content_box_inset.horizontal_axis_sum())
                .maybe_clamp(min_size.width, max_size.width)
                .max(padding_border_size.width);
            container_content_box.width =
                f32_max(0.0, container_border_box.width - content_box_inset.horizontal_axis_sum());
        }

        if intrinsic_row_contribution_changed && !has_percentage_row {
            container_border_box.height = resolved_style_size
                .get(AbstractAxis::Block)
                .unwrap_or_else(|| final_row_sum + content_box_inset.vertical_axis_sum())
                .maybe_clamp(min_size.height, max_size.height)
                .max(padding_border_size.height);
            container_content_box.height =
                f32_max(0.0, container_border_box.height - content_box_inset.vertical_axis_sum());
        }
    }

    // If only the container's size has been requested
    if run_mode == RunMode::ComputeSize {
        return LayoutOutput::from_outer_size(container_border_box);
    }

    // VIPER-PATCH(subgrid-sizing): the grid's own items only, from here.
    items.truncate(item_count);

    // 8. Track Alignment

    // Align columns
    let inline_size_without_scrollbar = f32_max(container_border_box.width - padding_border_size.width, 0.0);
    let inline_scrollbar_gutter_for_alignment = f32_min(scrollbar_gutter.x, inline_size_without_scrollbar);
    align_tracks(
        container_content_box.get(AbstractAxis::Inline),
        Line {
            start: padding.left + if direction.is_rtl() { inline_scrollbar_gutter_for_alignment } else { 0.0 },
            end: padding.right + if direction.is_rtl() { 0.0 } else { inline_scrollbar_gutter_for_alignment },
        },
        Line { start: border.left, end: border.right },
        &mut columns,
        justify_content,
        direction.is_rtl(),
    );
    // Align rows
    align_tracks(
        container_content_box.get(AbstractAxis::Block),
        Line { start: padding.top, end: padding.bottom },
        Line { start: border.top, end: border.bottom },
        &mut rows,
        align_content,
        false,
    );

    // 9. Size, Align, and Position Grid Items

    #[cfg_attr(not(feature = "content_size"), allow(unused_mut))]
    let mut item_overflow_rect = Rect::ZERO;

    // Out-of-flow candidates in document order: direct out-of-flow children of the grid
    // interleaved with candidates bubbled from in-flow children's subtrees. These are laid out
    // by the out-of-flow positioning pass (`compute_oof_layout`), which runs after this algorithm.
    let mut oof_candidates = OofCandidates::new();

    let container_alignment_styles = InBothAbsAxis { horizontal: justify_items, vertical: align_items };

    // Position in-flow children (stored in items vector)
    // VIPER-PATCH(last-baseline): through one function, which `justify-self: last baseline` groups call twice.
    // VIPER-PATCH(layout-float-alias): the alias.
    let position_item = |tree: &mut Tree, index: usize, item: &mut GridItem, inline_shims: Line<LayoutFloat>| {
        // VIPER-PATCH(subgrid-placement): a subgrid lays its subgridded axes out in the parent's final tracks.
        let subgrid = subgrids.binary_search_by_key(&index, |subgrid| subgrid.index).ok().map(|at| &subgrids[at]);
        if let Some(subgrid) = subgrid {
            // VIPER-PATCH(subgrid-sizing): and the grid's gaps.
            let tracks = subgrid.tracks(item, &columns, &rows, direction.is_rtl(), own_gap);
            tree.set_subgrid_tracks(item.node, Some(tracks));
        }
        // Tracks are stored in logical order. In RTL the physical offsets are assigned
        // right-to-left, so an item's physical left edge is derived from its logical end
        // line and its physical right edge from its logical start line.
        let grid_area = Rect {
            top: rows[item.row_indexes.start as usize + 1].offset,
            bottom: rows[item.row_indexes.end as usize].offset,
            left: if direction.is_rtl() {
                columns[item.column_indexes.end as usize - 1].offset
            } else {
                columns[item.column_indexes.start as usize + 1].offset
            },
            right: if direction.is_rtl() {
                columns[item.column_indexes.start as usize].offset
            } else {
                columns[item.column_indexes.end as usize].offset
            },
        };
        // VIPER-PATCH(subgrid-placement): the item's placement, kept until its tracks are taken back.
        let placed = align_and_position_item(
            tree,
            item.node,
            index as u32,
            // VIPER-PATCH(subgrid-placement): its subgridded axes.
            subgrid.map_or(InBothAbsAxis { horizontal: false, vertical: false }, |subgrid| subgrid.axes),
            grid_area,
            Size { width: grid_area.right - grid_area.left, height: grid_area.bottom - grid_area.top },
            container_alignment_styles,
            Size { width: inline_shims, height: Line { start: item.baseline_shim, end: item.last_baseline_shim } },
            direction,
            container_border_box.width,
            border,
            #[cfg(feature = "content_size")]
            is_scroll_container,
            &mut item.oof_candidates,
        );
        // VIPER-PATCH(subgrid-placement): its tracks only for that layout.
        if subgrid.is_some() {
            tree.set_subgrid_tracks(item.node, None);
        }
        placed
    };
    let inline_shims = justify_last_baseline_shims(&mut items, direction, |index, item| {
        let (_, location, _, _) = position_item(tree, index, item, Line { start: 0.0, end: 0.0 });
        item.oof_candidates = OofCandidates::new();
        location.x
    });
    for (index, item) in items.iter_mut().enumerate() {
        #[cfg_attr(not(feature = "content_size"), allow(unused_variables))]
        let (overflow_contribution, location, size, final_baselines) =
            position_item(tree, index, item, inline_shims[index]);
        item.y_position = location.y;
        item.height = size.height;
        // VIPER-PATCH(last-baseline): for the container's last baseline.
        item.final_baselines = final_baselines;

        #[cfg(feature = "content_size")]
        {
            item_overflow_rect = item_overflow_rect.union(overflow_contribution);
        }
    }

    // Position hidden and absolutely positioned children, merging in the candidates bubbled out
    // of in-flow children's subtrees (`items` is sorted by `source_order`, i.e. child index)
    let mut order = items.len() as u32;
    let mut in_flow_items = items.iter_mut().peekable();
    (0..tree.child_count(node)).for_each(|index| {
        if let Some(item) = in_flow_items.next_if(|item| item.source_order as usize == index) {
            oof_candidates.append(&mut item.oof_candidates);
            return;
        }

        let child = tree.get_child_id(node, index);
        let child_style = tree.get_grid_child_style(child);

        // Position hidden child
        if child_style.box_generation_mode() == BoxGenerationMode::None {
            drop(child_style);
            tree.set_unrounded_layout(child, &Layout::with_order(order));
            tree.perform_child_layout(
                child,
                Size::NONE,
                Size::NONE,
                Size::MAX_CONTENT,
                SizingMode::InherentSize,
                Line::FALSE,
            );
            order += 1;
            return;
        }

        // Emit out-of-flow children as candidates for the out-of-flow positioning pass
        // (`compute_oof_layout`), which lays out those for which this grid is the containing
        // block after this algorithm has run (resolving their grid areas from the detailed grid
        // info recorded below).
        if child_style.position().is_out_of_flow() {
            let position = child_style.position();
            let item_direction = child_style.direction();
            let justify_self = child_style.justify_self().unwrap_or(justify_items).resolve_self_relative(
                item_direction,
                direction,
                true,
            );
            let align_self =
                child_style.align_self().unwrap_or(align_items).resolve_self_relative(item_direction, direction, false);

            // The static-position rectangle: the grid area determined by the grid-placement
            // properties when this grid is the child's containing block, and otherwise the
            // grid's content box, as if the child were the sole grid item in a grid area
            // coinciding with the grid's content edges (grid placement does not apply when the
            // grid is not the containing block).
            // https://www.w3.org/TR/css-grid-1/#static-position
            let area = if containing_block_claims.for_position(position) {
                resolve_static_position_grid_area(
                    &child_style,
                    &name_resolver,
                    final_row_counts,
                    final_col_counts,
                    &rows,
                    &columns,
                    direction,
                    border,
                    scrollbar_gutter,
                    container_border_box,
                )
            } else {
                Rect {
                    left: border.left + padding.left + if direction.is_rtl() { scrollbar_gutter.x } else { 0.0 },
                    right: container_border_box.width
                        - border.right
                        - padding.right
                        - if direction.is_rtl() { 0.0 } else { scrollbar_gutter.x },
                    top: border.top + padding.top,
                    bottom: container_border_box.height - border.bottom - padding.bottom - scrollbar_gutter.y,
                }
            };
            drop(child_style);

            oof_candidates.push(OofCandidate {
                node: child,
                order,
                position,
                static_position: Point {
                    x: AxisStaticPosition::from_alignment(
                        justify_self,
                        Line { start: area.left, end: area.right },
                        direction.is_rtl(),
                    ),
                    y: AxisStaticPosition::from_alignment(
                        align_self,
                        Line { start: area.top, end: area.bottom },
                        false,
                    ),
                },
            });

            order += 1;
        }
    });

    let absolute_position_inset = border
        + Rect {
            left: if direction.is_rtl() { scrollbar_gutter.x } else { 0.0 },
            right: if direction.is_rtl() { 0.0 } else { scrollbar_gutter.x },
            top: 0.0,
            bottom: scrollbar_gutter.y,
        };
    let absolute_position_area = container_border_box - absolute_position_inset.sum_axes();
    let absolute_position_offset = Point { x: absolute_position_inset.left, y: absolute_position_inset.top };
    // Store the detailed grid info before the out-of-flow positioning pass so that the pass can
    // resolve the grid areas of out-of-flow boxes whose containing block is this grid
    let areas =
        name_resolver.populate_detailed_line_resolvers(&mut detailed_row_line_names, &mut detailed_column_line_names);
    tree.set_detailed_grid_info(
        node,
        DetailedGridInfo {
            rows: DetailedGridTracksInfo::from_grid_tracks_and_track_count(
                final_row_counts,
                rows,
                detailed_row_line_names,
            ),
            columns: DetailedGridTracksInfo::from_grid_tracks_and_track_count(
                final_col_counts,
                columns,
                detailed_column_line_names,
            ),
            items: items.iter().map(DetailedGridItemsInfo::from_grid_item).collect(),
            areas,
        },
    );

    let oof_positioning_area =
        Some(OofPositioningArea { size: absolute_position_area, offset: absolute_position_offset });

    // If there are no in-flow items then return the container size and the overflow (no baseline)
    if items.is_empty() {
        #[cfg(feature = "content_size")]
        let mut output = {
            let mut overflow_rect = item_overflow_rect;
            if is_scroll_container {
                overflow_rect.right += if direction.is_rtl() { padding.left } else { padding.right };
                overflow_rect.bottom += padding.bottom;
            }
            LayoutOutput::from_sizes(container_border_box, overflow_rect)
        };
        #[cfg(not(feature = "content_size"))]
        let mut output = LayoutOutput::from_outer_size(container_border_box);
        output.oof_candidates = oof_candidates;
        output.oof_positioning_area = oof_positioning_area;
        return output;
    }

    // Determine the grid container baseline(s) (currently we only compute the first baseline)
    // Layout containment suppresses the box's baseline for baseline-alignment purposes
    // VIPER-PATCH(layout-float-alias): the alias.
    let grid_container_baseline: Option<LayoutFloat> = if contain.suppresses_baseline() {
        None
    } else {
        // Get the row index of the first row containing items
        let first_row = items.iter().map(|item| item.row_indexes.start).min().unwrap();

        // Check if any items in *this row* participate in baseline alignment
        // (items with an auto block-axis margin do not participate: https://www.w3.org/TR/css-align-3/#baseline-align-self)
        let mut first_row_items = items.iter().filter(|item| item.row_indexes.start == first_row);
        let first_item = first_row_items.next().unwrap();
        let item = if first_item.participates_in_baseline_alignment() {
            first_item
        } else {
            first_row_items.find(|item| item.participates_in_baseline_alignment()).unwrap_or(first_item)
        };

        // VIPER-PATCH(last-baseline): without a first-baseline group, the last-baseline group of items that end in the
        // first row (step 2 of the Grid 2 Editor's Draft's "Grid Container Baselines", read 2026-10-23).
        let ends_in_first_row = |item: &&GridItem| item.row_indexes.end == first_row + 2;
        let last_group =
            items.iter().filter(ends_in_first_row).find(|item| item.participates_in_last_baseline_alignment());
        match last_group {
            Some(group_item) if !item.participates_in_baseline_alignment() => {
                Some(group_item.y_position + group_item.final_baselines.last.unwrap_or(group_item.height))
            }
            // VIPER-PATCH(grid-first-baseline-own): an item that shares no baseline gives its own first baseline.
            _ => Some(item.y_position + item.baseline.or_else(|| own_first_baseline(item)).unwrap_or(item.height)),
        }
    };

    // VIPER-PATCH(last-baseline): the container's last baseline (the Grid 2 Editor's Draft's "Grid Container
    // Baselines", "first" and "last" inverted).
    let grid_container_last_baseline = if contain.suppresses_baseline() { None } else { grid_last_baseline(&items) };

    // A scroll container's own padding at the end of the content is part of its scrollable
    // overflow region, so it is included in the in-flow overflow rect. Boxes that are not
    // scroll containers do not extend their overflow region by their own padding.
    #[cfg(feature = "content_size")]
    let scrollable_overflow_rect = {
        let mut overflow_rect = item_overflow_rect;
        if is_scroll_container {
            overflow_rect.right += if direction.is_rtl() { padding.left } else { padding.right };
            overflow_rect.bottom += padding.bottom;
        }
        overflow_rect
    };
    #[cfg(not(feature = "content_size"))]
    let scrollable_overflow_rect = item_overflow_rect;

    let mut output = LayoutOutput::from_sizes_and_baselines(
        container_border_box,
        scrollable_overflow_rect,
        // VIPER-PATCH(last-baseline): and the last baseline.
        Baselines { first: grid_container_baseline, last: grid_container_last_baseline },
    );
    output.oof_candidates = oof_candidates;
    output.oof_positioning_area = oof_positioning_area;
    output
}

/// The items of a grid's subgrid items, each in the grid's lines and with its extra margins, for them to size the
/// tracks of their subgridded axes (CSS Grid 2 section 9); the subgrid items themselves size those of their others
/// only. `gap` is the grid's own, `parent_size` its content box.
// VIPER-PATCH(subgrid-sizing): the function.
// VIPER-PATCH(subgrid-own-tracks): and records where each subgrid's are, after `items`. `handled` is, per axis,
// whether the grid sizes the own tracks of its subgrid items that do not subgrid that axis and subgrid the other.
fn collect_subgrid_items<Tree: LayoutGridContainer>(
    tree: &mut Tree,
    items: &mut [GridItem],
    subgrids: &mut [SubgridItem<Tree::CustomIdent>],
    gap: InBothAbsAxis<LayoutFloat>,
    parent_size: Size<Option<LayoutFloat>>,
    handled: InBothAbsAxis<bool>,
) -> Vec<GridItem> {
    let inputs = collect_inputs(parent_size);
    let mut collected = Vec::new();
    for subgrid in subgrids {
        let item = &mut items[subgrid.index];
        // VIPER-PATCH(subgrid-own-tracks): one whose own tracks the grid does not size hands over its items only when
        // it is its area less its margins in the axis it does not subgrid, where they are measured across it;
        // otherwise it sizes the parent's tracks as an ordinary item.
        let fallback =
            (!subgrid.axes.horizontal && !handled.horizontal) || (!subgrid.axes.vertical && !handled.vertical);
        let fills = (subgrid.axes.horizontal || item.fills_area(AbsoluteAxis::Horizontal))
            && (subgrid.axes.vertical || item.fills_area(AbsoluteAxis::Vertical));
        if fallback && !fills {
            continue;
        }
        item.sizes_tracks = Size { width: !subgrid.axes.horizontal, height: !subgrid.axes.vertical };
        let mut collect = subgrid::Collect::new(subgrid, item, gap);
        collect.fallback = fallback;
        grid_layout(tree, item.node, inputs, false, Some(&mut collect));
        if collect.ordinary {
            item.sizes_tracks = Size { width: true, height: true };
            continue;
        }
        let start = collected.len();
        collected.extend(subgrid::translate(subgrid, item, collect.items));
        subgrid.collected = start + items.len()..collected.len() + items.len();
    }
    collected
}

/// The input of a subgrid's layout that collects its items, in a parent of content box `parent_size`
// VIPER-PATCH(subgrid-own-tracks): the function, from collect_subgrid_items.
fn collect_inputs(parent_size: Size<Option<LayoutFloat>>) -> LayoutInput {
    LayoutInput {
        run_mode: RunMode::PerformLayout,
        sizing_mode: SizingMode::InherentSize,
        axis: RequestedAxis::Both,
        known_dimensions: Size::NONE,
        known_dimensions_are_definite: Size { width: true, height: true },
        parent_size,
        available_space: Size::MAX_CONTENT,
        vertical_margins_are_collapsible: Line::FALSE,
    }
}

/// A grid's tracks as it sizes the own tracks of its subgrid items of one axis
// VIPER-PATCH(subgrid-own-tracks): the struct.
struct OwnTracks<'a> {
    /// The axis whose own tracks are sized: the axis the items do not subgrid
    axis: AbstractAxis,
    /// The grid's columns
    columns: &'a [GridTrack],
    /// The grid's rows
    rows: &'a [GridTrack],
    /// Whether the grid's tracks of the other axis are sized too
    sized: bool,
    /// Whether the grid's tracks of `axis` are not sized yet: a span of them is the sum of their definite maximums,
    /// and indefinite if one has none
    estimate: bool,
    /// The grid's own gaps
    gap: InBothAbsAxis<LayoutFloat>,
}

/// Size the own tracks of `own.axis` of each of the grid's subgrid items that subgrids the other axis only, in the
/// item's box in the grid's tracks of that axis, which are sized, and give its collected items their areas there:
/// the items of a subgrid of one axis are measured in its own tracks of the other (CSS Grid 2 section 12.1).
/// `parent_size` is the grid's content box. A subgrid of one axis inside a subgrid of both, or whose own axis the
/// subgrid of one axis it is in subgrids, is not among them: collect_subgrid_items keeps its earlier fallback.
// VIPER-PATCH(subgrid-own-tracks): the function.
fn size_own_tracks<Tree: LayoutGridContainer>(
    tree: &mut Tree,
    items: &mut [GridItem],
    subgrids: &[SubgridItem<Tree::CustomIdent>],
    own: &OwnTracks<'_>,
    parent_size: Size<Option<LayoutFloat>>,
) {
    let axis = own.axis;
    let (absolute, other) = (axis.as_abs_naive(), axis.other().as_abs_naive());
    for subgrid in subgrids.iter().filter(|subgrid| !subgrid.axes.get(absolute) && subgrid.axes.get(other)) {
        let item = &items[subgrid.index];
        let tracks = if axis == AbstractAxis::Inline { own.columns } else { own.rows };
        let span = tracks[item.track_range_excluding_lines(axis)].iter();
        let area: Option<LayoutFloat> = if own.estimate {
            let basis = parent_size.get(axis);
            span.map(|track| track.max_track_sizing_function.definite_value(basis, |v, b| tree.calc(v, b))).sum()
        } else {
            Some(span.map(|track| track.base_size).sum())
        };
        let margins = item.margins_axis_sums_with_baseline_shims(parent_size.width, tree).get(axis);
        let size = item.known_dimensions(tree, Size::NONE.with(axis, area)).get(axis);
        let available =
            area.map_or(AvailableSpace::MaxContent, |area| AvailableSpace::Definite(f32_max(area - margins, 0.0)));
        let inputs = LayoutInput {
            known_dimensions: Size::NONE.with(axis, size),
            available_space: Size::MAX_CONTENT.with(axis, available),
            ..collect_inputs(parent_size)
        };
        let mut collect = subgrid::Collect::new(subgrid, item, own.gap);
        if own.sized {
            collect.sized(subgrid, item, own.columns, own.rows);
        }
        collect.own = Some(axis);
        grid_layout(tree, item.node, inputs, false, Some(&mut collect));
        let measured = subgrid::translate(subgrid, &items[subgrid.index], collect.items);
        // The same items as collected, in the same order, unless a nested subgrid whose own tracks are not sized here
        // decided otherwise in the subgrid's box: then the subgrid sizes the parent's tracks as an ordinary item
        if measured.len() != subgrid.collected.len() {
            items[subgrid.index].sizes_tracks = Size { width: true, height: true };
            items[subgrid.collected.clone()]
                .iter_mut()
                .for_each(|item| item.sizes_tracks = Size { width: false, height: false });
            continue;
        }
        for (item, measured) in items[subgrid.collected.clone()].iter_mut().zip(measured) {
            item.own_area = measured.own_area;
            item.subgrid_margin = measured.subgrid_margin;
            item.grid_area_size_cache = None;
        }
    }
}

/// Resolve the static-position rectangle (the grid area determined by the grid-placement
/// properties) for an out-of-flow child of a positioned grid container.
///
/// Content alignment (align-content/justify-content) may distribute free space before, between,
/// or after tracks. Grid lines used by absolutely positioned items resolve to the edges of the
/// tracks adjacent to the line rather than to the raw gutter offset:
///   - As a start edge, a line resolves to the start of the track that follows it
///   - As an end edge, a line resolves to the end of the track that precedes it
#[allow(clippy::too_many_arguments)]
fn resolve_static_position_grid_area<S: CheapCloneStr>(
    child_style: &impl GridItemStyle<CustomIdent = S>,
    name_resolver: &NamedLineResolver<S>,
    final_row_counts: TrackCounts,
    final_col_counts: TrackCounts,
    rows: &[GridTrack],
    columns: &[GridTrack],
    direction: Direction,
    // VIPER-PATCH(layout-float-alias): the alias.
    border: Rect<LayoutFloat>,
    scrollbar_gutter: Point<LayoutFloat>,
    container_border_box: Size<LayoutFloat>,
) -> Rect<LayoutFloat> {
    // Convert grid-col-{start/end} into Option's of indexes into the columns vector
    // The Option is None if the style property is Auto and an unresolvable Span
    let maybe_col_indexes = name_resolver
        .resolve_column_names(&child_style.grid_column())
        .into_origin_zero(final_col_counts.explicit)
        .resolve_absolutely_positioned_grid_tracks()
        .map(|maybe_grid_line| {
            maybe_grid_line.and_then(|line: OriginZeroLine| line.try_into_track_vec_index(final_col_counts))
        });
    // Convert grid-row-{start/end} into Option's of indexes into the row vector
    // The Option is None if the style property is Auto and an unresolvable Span
    let maybe_row_indexes = name_resolver
        .resolve_row_names(&child_style.grid_row())
        .into_origin_zero(final_row_counts.explicit)
        .resolve_absolutely_positioned_grid_tracks()
        .map(|maybe_grid_line| {
            maybe_grid_line.and_then(|line: OriginZeroLine| line.try_into_track_vec_index(final_row_counts))
        });

    /// Resolve a grid line (by track vector index) used as a start edge to a position
    // VIPER-PATCH(layout-float-alias): the alias.
    fn line_as_start_edge(tracks: &[GridTrack], index: usize) -> LayoutFloat {
        tracks.get(index + 1).unwrap_or(&tracks[index]).offset
    }
    /// Resolve a grid line (by track vector index) used as an end edge to a position
    // VIPER-PATCH(layout-float-alias): the alias.
    fn line_as_end_edge(tracks: &[GridTrack], index: usize) -> LayoutFloat {
        if index == 0 {
            tracks.get(1).unwrap_or(&tracks[0]).offset
        } else {
            tracks[index].offset
        }
    }
    // In RTL, tracks remain in logical order but physical offsets are assigned
    // right-to-left: a line used as an inline-start edge resolves to the physical
    // *right* edge of the track that follows it (its gutter's offset), and a line
    // used as an inline-end edge resolves to the physical *left* edge (offset) of
    // the track that precedes it.
    /// Resolve a grid line used as an inline-start edge to a physical right x-position (RTL)
    // VIPER-PATCH(layout-float-alias): the alias.
    fn rtl_line_as_start_edge(tracks: &[GridTrack], index: usize) -> LayoutFloat {
        if tracks.len() > index + 1 {
            // The gutter's offset is the physical right edge of the track that follows the line
            tracks[index].offset
        } else if index == 0 {
            tracks[0].offset
        } else {
            // No track follows the line: resolve to the line itself, which is the physical
            // left edge of the track that precedes it (the trailing gutter is assigned its
            // offset before any alignment offset is applied, so it cannot be used here)
            tracks[index - 1].offset
        }
    }
    /// Resolve a grid line used as an inline-end edge to a physical left x-position (RTL)
    // VIPER-PATCH(layout-float-alias): the alias.
    fn rtl_line_as_end_edge(tracks: &[GridTrack], index: usize) -> LayoutFloat {
        if index == 0 {
            tracks[0].offset
        } else {
            tracks[index - 1].offset
        }
    }

    // In RTL the item's physical left edge derives from its logical end line and its
    // physical right edge from its logical start line.
    let (grid_area_left, grid_area_right) = if direction.is_rtl() {
        (
            maybe_col_indexes
                .end
                .map(|index| rtl_line_as_end_edge(columns, index))
                .unwrap_or(border.left + scrollbar_gutter.x),
            maybe_col_indexes
                .start
                .map(|index| rtl_line_as_start_edge(columns, index))
                .unwrap_or(container_border_box.width - border.right),
        )
    } else {
        (
            maybe_col_indexes.start.map(|index| line_as_start_edge(columns, index)).unwrap_or(border.left),
            maybe_col_indexes
                .end
                .map(|index| line_as_end_edge(columns, index))
                .unwrap_or(container_border_box.width - border.right - scrollbar_gutter.x),
        )
    };

    Rect {
        top: maybe_row_indexes.start.map(|index| line_as_start_edge(rows, index)).unwrap_or(border.top),
        bottom: maybe_row_indexes
            .end
            .map(|index| line_as_end_edge(rows, index))
            .unwrap_or(container_border_box.height - border.bottom - scrollbar_gutter.y),
        left: grid_area_left,
        right: grid_area_right,
    }
}

/// Information from the computation of grid
#[derive(Debug, Clone, PartialEq)]
pub struct DetailedGridInfo<S: CheapCloneStr = DefaultCheapStr> {
    /// <https://drafts.csswg.org/css-grid-1/#grid-row>
    pub rows: DetailedGridTracksInfo<S>,
    /// <https://drafts.csswg.org/css-grid-1/#grid-column>
    pub columns: DetailedGridTracksInfo<S>,
    /// <https://drafts.csswg.org/css-grid-1/#grid-items>
    pub items: Vec<DetailedGridItemsInfo>,
    /// Grid area edge lookup used to resolve the grid placements of absolutely positioned children
    areas: GridAreasMap<S>,
}

impl<S: CheapCloneStr> DetailedGridTracksInfo<S> {
    /// Resolve an absolute placement in this axis to physical start and end coordinates
    fn resolve_absolute_grid_axis(
        &self,
        placement: Line<GridPlacement<S>>,
        areas: &GridAreasMap<S>,
        axis: GridAreaAxis,
        // VIPER-PATCH(layout-float-alias): the alias.
        padding_start: LayoutFloat,
        padding_end: LayoutFloat,
        is_reversed: bool,
        // VIPER-PATCH(layout-float-alias): the alias.
    ) -> Line<LayoutFloat> {
        let track_counts = TrackCounts {
            negative_implicit: self.negative_implicit_tracks,
            explicit: self.explicit_tracks,
            positive_implicit: self.positive_implicit_tracks,
        };
        let min_line = -(track_counts.negative_implicit as i16);
        let max_line = (track_counts.explicit + track_counts.positive_implicit) as i16;
        // Resolve the placement to a pair of (sorted) lines first, and only then treat lines
        // that fall outside the grid as `auto`. A placement whose lines end up swapped (e.g.
        // `grid-column: 3 / 1`, or a non-existent named line which resolves past the end of the
        // explicit grid) is normalized before the out-of-grid check, so e.g. `foo / 3` on a
        // 2-column grid resolves to the area between line 3 and the end padding edge.
        let placement = self
            .line_names
            .resolve_line_names(&placement, areas, axis, self.explicit_tracks)
            .into_origin_zero(self.explicit_tracks)
            .resolve_absolutely_positioned_grid_tracks()
            .map(|line| line.filter(|line| line.0 >= min_line && line.0 <= max_line))
            .map(|line| line.and_then(|line| line.try_into_track_vec_index(track_counts).map(|index| index / 2)));
        let start_position = placement
            .start
            .and_then(|line| {
                (line < self.positions.len())
                    .then(|| self.absolute_track_edge(line, true, is_reversed))
                    .or_else(|| self.positions.last().map(|track| if is_reversed { track.start } else { track.end }))
                    .or(self.empty_axis_line)
            })
            .unwrap_or(if is_reversed { padding_end } else { padding_start });
        let end_position = placement
            .end
            .and_then(|line| {
                line.checked_sub(1)
                    .filter(|&line| line < self.positions.len())
                    .map(|line| self.absolute_track_edge(line, false, is_reversed))
                    .or_else(|| self.positions.first().map(|track| if is_reversed { track.end } else { track.start }))
                    .or(self.empty_axis_line)
            })
            .unwrap_or(if is_reversed { padding_start } else { padding_end });

        // An area whose lines all fall within a collapsed run is zero-sized and anchored at its
        // logical start edge (as in Chrome; Gecko anchors it before the shared gutter instead).
        if is_reversed {
            Line { start: f32_min(start_position, end_position), end: start_position }
        } else {
            Line { start: start_position, end: f32_max(start_position, end_position) }
        }
    }

    /// Resolve a track edge, excluding gutters that overlap across a collapsed track run.
    // VIPER-PATCH(layout-float-alias): the alias.
    fn absolute_track_edge(&self, index: usize, is_start: bool, is_reversed: bool) -> LayoutFloat {
        let range_index = self.collapsed_tracks.partition_point(|range| range.end <= index);
        let range = self.collapsed_tracks.get(range_index).filter(|range| range.contains(&index));
        let track = range
            .and_then(|range| {
                let adjacent = if is_start { Some(range.end) } else { range.start.checked_sub(1) };
                adjacent.and_then(|index| self.positions.get(index))
            })
            .unwrap_or(&self.positions[index]);
        // Collapsed gutters overlap: a start edge follows the shared gutter, while an end
        // edge precedes it.
        if is_start != is_reversed {
            track.start
        } else {
            track.end
        }
    }
}

impl<S: CheapCloneStr> DetailedGridInfo<S> {
    /// Write the used row track sizes and line names to the passed writer in the resolved value
    /// format of the `grid-template-rows` property
    /// (see <https://www.w3.org/TR/css-grid-1/#resolved-track-list>)
    /// Track sizes are divided by `zoom` (the container's effective CSS `zoom`, or `1.0`) to give unzoomed px.
    // VIPER-PATCH(layout-float-alias): the alias.
    pub fn write_grid_template_rows(&self, out: &mut impl core::fmt::Write, zoom: LayoutFloat) -> core::fmt::Result {
        self.rows.write_track_list(out, zoom)
    }

    /// Write the used column track sizes and line names to the passed writer in the resolved value
    /// format of the `grid-template-columns` property
    /// (see <https://www.w3.org/TR/css-grid-1/#resolved-track-list>)
    /// Track sizes are divided by `zoom` (the container's effective CSS `zoom`, or `1.0`) to give unzoomed px.
    // VIPER-PATCH(layout-float-alias): the alias.
    pub fn write_grid_template_columns(&self, out: &mut impl core::fmt::Write, zoom: LayoutFloat) -> core::fmt::Result {
        self.columns.write_track_list(out, zoom)
    }

    /// Serialize the used row track sizes and line names in the resolved value format of the
    /// `grid-template-rows` property (see <https://www.w3.org/TR/css-grid-1/#resolved-track-list>)
    /// Track sizes are divided by `zoom` (the container's effective CSS `zoom`, or `1.0`) to give unzoomed px.
    // VIPER-PATCH(layout-float-alias): the alias.
    pub fn grid_template_rows(&self, zoom: LayoutFloat) -> String {
        self.rows.to_track_list_string(zoom)
    }

    /// Serialize the used column track sizes and line names in the resolved value format of the
    /// `grid-template-columns` property (see <https://www.w3.org/TR/css-grid-1/#resolved-track-list>)
    /// Track sizes are divided by `zoom` (the container's effective CSS `zoom`, or `1.0`) to give unzoomed px.
    // VIPER-PATCH(layout-float-alias): the alias.
    pub fn grid_template_columns(&self, zoom: LayoutFloat) -> String {
        self.columns.to_track_list_string(zoom)
    }

    /// Resolve the physical grid area for an absolutely positioned box from its grid placement.
    /// The padding box and returned area use coordinates relative to the grid container's border box.
    pub fn resolve_absolute_grid_area(
        &self,
        grid_row: Line<GridPlacement<S>>,
        grid_column: Line<GridPlacement<S>>,
        direction: Direction,
        // VIPER-PATCH(layout-float-alias): the alias.
        padding_box: Rect<LayoutFloat>,
    ) -> Rect<LayoutFloat> {
        let columns = self.columns.resolve_absolute_grid_axis(
            grid_column,
            &self.areas,
            GridAreaAxis::Column,
            padding_box.left,
            padding_box.right,
            direction.is_rtl(),
        );
        let rows = self.rows.resolve_absolute_grid_axis(
            grid_row,
            &self.areas,
            GridAreaAxis::Row,
            padding_box.top,
            padding_box.bottom,
            false,
        );
        Rect { left: columns.start, right: columns.end, top: rows.start, bottom: rows.end }
    }

    /// Compute the location and size of the grid area occupied by the item at `item_index` (an
    /// index into [`DetailedGridInfo::items`]), relative to the grid container's border box.
    ///
    /// The edges resolve to the edges of the tracks bounding the item's grid area (a start line
    /// resolves to the start of the track that follows it and an end line to the end of the track
    /// that precedes it), so the area excludes any gutter or content-alignment spacing around it.
    ///
    /// Returns `None` if `item_index` is out of bounds.
    // VIPER-PATCH(layout-float-alias): the alias.
    pub fn item_grid_area(&self, item_index: usize) -> Option<(Point<LayoutFloat>, Size<LayoutFloat>)> {
        let item = self.items.get(item_index)?;
        let start_col = self.columns.positions[item.column_start as usize - 1];
        let end_col = self.columns.positions[item.column_end as usize - 2];
        let left = f32_min(start_col.start, end_col.start);
        let right = f32_max(start_col.end, end_col.end);
        let top = self.rows.positions[item.row_start as usize - 1].start;
        let bottom = self.rows.positions[item.row_end as usize - 2].end;
        Some((Point { x: left, y: top }, Size { width: right - left, height: bottom - top }))
    }
}

/// Information from the computation of grids tracks
#[derive(Debug, Clone, PartialEq)]
pub struct DetailedGridTracksInfo<S: CheapCloneStr = DefaultCheapStr> {
    /// Number of leading implicit grid tracks
    pub negative_implicit_tracks: u16,
    /// Number of explicit grid tracks
    pub explicit_tracks: u16,
    /// Number of trailing implicit grid tracks
    pub positive_implicit_tracks: u16,

    /// The start and end position of each track relative to the grid container's border box.
    /// These positions account for the container's border and padding, the `gap` property,
    /// content alignment (`align-content`/`justify-content`), and collapsed tracks.
    // VIPER-PATCH(layout-float-alias): the alias.
    pub positions: Vec<Line<LayoutFloat>>,

    /// Sorted, disjoint ranges of collapsed `auto-fit` tracks (indices into `positions`), whose
    /// adjacent gutters overlap when resolving absolute grid-area edges. Empty (and never
    /// allocated) unless a track collapsed.
    pub collapsed_tracks: Vec<Range<usize>>,

    /// The position of the axis' single grid line relative to the grid container's border box
    /// when the axis has no tracks (an empty grid still contains one grid line in each axis,
    /// positioned by content alignment). `None` when the axis has tracks.
    // VIPER-PATCH(layout-float-alias): the alias.
    pub empty_axis_line: Option<LayoutFloat>,

    /// The names of each *explicit* grid line. Stored line `i` (0-indexed) bounds the start of
    /// explicit track `i`; use [`DetailedGridTracksInfo::names_for_line`] or
    /// [`DetailedGridTracksInfo::iter_line_names`] for indices relative to the full grid
    /// (including implicit tracks). Empty if the grid has no named lines.
    pub line_names: GridLineNames<S>,
}

impl<S: CheapCloneStr> DetailedGridTracksInfo<S> {
    /// Get the start and end position of each track relative to the grid container's border box,
    /// along with the index ranges of any runs of collapsed `auto-fit` tracks
    // VIPER-PATCH(layout-float-alias): the alias.
    fn positions_from_grid_track_layout(grid_tracks: &[GridTrack]) -> (Vec<Line<LayoutFloat>>, Vec<Range<usize>>) {
        let mut positions = Vec::with_capacity(grid_tracks.len() / 2);
        let mut collapsed_tracks: Vec<Range<usize>> = Vec::new();
        for track in grid_tracks.iter().filter(|track| track.kind == GridTrackKind::Track) {
            if track.is_collapsed {
                let index = positions.len();
                match collapsed_tracks.last_mut() {
                    Some(range) if range.end == index => range.end += 1,
                    _ => collapsed_tracks.push(index..index + 1),
                }
            }
            positions.push(Line { start: track.offset, end: track.offset + track.base_size });
        }
        (positions, collapsed_tracks)
    }

    /// Construct DetailedGridTracksInfo from TrackCounts and GridTracks
    fn from_grid_tracks_and_track_count(
        track_count: TrackCounts,
        grid_tracks: Vec<GridTrack>,
        line_names: GridLineNames<S>,
    ) -> Self {
        let (positions, collapsed_tracks) = DetailedGridTracksInfo::<S>::positions_from_grid_track_layout(&grid_tracks);
        // An axis with no tracks consists of a single gutter whose offset is where the axis'
        // single grid line was positioned by content alignment
        let empty_axis_line = if positions.is_empty() { grid_tracks.first().map(|track| track.offset) } else { None };
        DetailedGridTracksInfo {
            negative_implicit_tracks: track_count.negative_implicit,
            explicit_tracks: track_count.explicit,
            positive_implicit_tracks: track_count.positive_implicit,
            positions,
            collapsed_tracks,
            empty_axis_line,
            line_names,
        }
    }

    /// The names of the grid line with the passed 0-indexed line index, where line `i` bounds
    /// the start of track `i` of the full grid (including implicit tracks).
    /// Returns an empty slice if the line has no names or the index is out of range.
    pub fn names_for_line(&self, line_index: usize) -> &[S] {
        match line_index.checked_sub(self.negative_implicit_tracks as usize) {
            Some(stored_index) => self.line_names.line(stored_index),
            None => &[],
        }
    }

    /// Iterate over the name group (`&[S]`) of each grid line of the full grid (including
    /// implicit tracks) in line order, yielding empty groups for unnamed (implicit) lines.
    /// Yields nothing if the grid has no named lines.
    pub fn iter_line_names(&self) -> GridLineNamesIter<'_, S> {
        if self.line_names.is_empty() {
            return self.line_names.iter();
        }
        let total_line_count = self.positions.len() + 1;
        let leading_empty = self.negative_implicit_tracks as usize;
        let trailing_empty = total_line_count.saturating_sub(leading_empty + self.line_names.line_count());
        self.line_names.iter_padded(leading_empty, trailing_empty)
    }

    /// Write the used track sizes and line names of this axis to the passed writer in the
    /// resolved value format of the `grid-template-rows`/`grid-template-columns` properties
    /// (see <https://www.w3.org/TR/css-grid-1/#resolved-track-list>)
    /// Track sizes are divided by `zoom` (the container's effective CSS `zoom`, or `1.0`) to give unzoomed px.
    // VIPER-PATCH(layout-float-alias): the alias.
    pub fn write_track_list(&self, out: &mut impl core::fmt::Write, zoom: LayoutFloat) -> core::fmt::Result {
        /// Write a bracketed line name group (e.g. `[foo bar]`)
        fn write_line_names<S: CheapCloneStr>(out: &mut impl core::fmt::Write, names: &[S]) -> core::fmt::Result {
            out.write_char('[')?;
            for (i, name) in names.iter().enumerate() {
                if i != 0 {
                    out.write_char(' ')?;
                }
                out.write_str(name.as_ref())?;
            }
            out.write_char(']')
        }

        if self.positions.is_empty() {
            return out.write_str("none");
        }

        let mut needs_space = false;
        for (track_index, position) in self.positions.iter().enumerate() {
            let names = self.names_for_line(track_index);
            if !names.is_empty() {
                if needs_space {
                    out.write_char(' ')?;
                }
                write_line_names(out, names)?;
                needs_space = true;
            }
            if needs_space {
                out.write_char(' ')?;
            }
            write!(out, "{}px", (position.end - position.start) / zoom)?;
            needs_space = true;
        }
        let trailing_names = self.names_for_line(self.positions.len());
        if !trailing_names.is_empty() {
            out.write_char(' ')?;
            write_line_names(out, trailing_names)?;
        }
        Ok(())
    }

    /// Serialize the used track sizes and line names of this axis in the resolved value format of
    /// the `grid-template-rows`/`grid-template-columns` properties
    /// (see <https://www.w3.org/TR/css-grid-1/#resolved-track-list>)
    /// Track sizes are divided by `zoom` (the container's effective CSS `zoom`, or `1.0`) to give unzoomed px.
    // VIPER-PATCH(layout-float-alias): the alias.
    pub fn to_track_list_string(&self, zoom: LayoutFloat) -> String {
        let mut out = String::new();
        self.write_track_list(&mut out, zoom).expect("writing to a String cannot fail");
        out
    }
}

/// Grid area information from the placement algorithm
///
/// The values is 1-indexed grid line numbers bounding the area.
/// This matches the Chrome and Firefox's format as of 2nd Jan 2024.
#[derive(Debug, Clone, PartialEq)]
pub struct DetailedGridItemsInfo {
    /// row-start with 1-indexed grid line numbers
    pub row_start: u16,
    /// row-end with 1-indexed grid line numbers
    pub row_end: u16,
    /// column-start with 1-indexed grid line numbers
    pub column_start: u16,
    /// column-end with 1-indexed grid line numbers
    pub column_end: u16,
}

/// Grid area information from the placement algorithm
impl DetailedGridItemsInfo {
    /// Construct from GridItems
    #[inline(always)]
    fn from_grid_item(grid_item: &GridItem) -> Self {
        /// Conversion from the indexes of Vec<GridTrack> into 1-indexed grid line numbers. See [`GridItem::row_indexes`] or [`GridItem::column_indexes`]
        #[inline(always)]
        fn to_one_indexed_grid_line(grid_track_index: u16) -> u16 {
            grid_track_index / 2 + 1
        }

        DetailedGridItemsInfo {
            row_start: to_one_indexed_grid_line(grid_item.row_indexes.start),
            row_end: to_one_indexed_grid_line(grid_item.row_indexes.end),
            column_start: to_one_indexed_grid_line(grid_item.column_indexes.start),
            column_end: to_one_indexed_grid_line(grid_item.column_indexes.end),
        }
    }
}

/// The first baseline of an item that shares no baseline, from its final layout, for the grid container's first
/// baseline when its first row has no baseline-sharing group: step 3 of CSS Grid 2's "Grid Container Baselines"
/// takes the first item's own baseline, else one synthesized from its border box (the caller's bottom edge), where
/// upstream took the item's bottom edge whether it had a baseline or not. A scroll container's is clamped to its
/// border box, as a baseline-aligned item's is (`resolve_item_baselines`).
// VIPER-PATCH(grid-first-baseline-own): the function.
fn own_first_baseline(item: &GridItem) -> Option<LayoutFloat> {
    let baseline = item.final_baselines.first?;
    if item.overflow.y.is_scroll_container() {
        Some(baseline.min(item.height).max(0.0))
    } else {
        Some(baseline)
    }
}

// VIPER-PATCH(last-baseline): the grid container's last baseline (the Grid 2 Editor's Draft's "Grid Container
// Baselines", read 2026-10-23, "first" and "last" inverted).
/// The last baseline of a grid container whose in-flow `items` are laid out, from its border box's top edge, taken
/// from its last row holding an item: the shared baseline of the row's last-baseline group (items whose areas end in
/// it), else of its first-baseline group (items whose areas start in it), else the last baseline of the last item in
/// grid order that has one, else one synthesized from the bottom edge of the last item's border box. Grid order is
/// traversed from the end: the largest row end, then column end, then the later item. Row indexes are into the
/// track vector, where lines and tracks alternate, so an area starts in the last row when its start line is two
/// before that row's end line.
// VIPER-PATCH(layout-float-alias): the alias.
fn grid_last_baseline(items: &[GridItem]) -> Option<LayoutFloat> {
    let last_row_end = items.iter().map(|item| item.row_indexes.end).max()?;
    let starts_in_last_row = |item: &&GridItem| item.row_indexes.start + 2 == last_row_end;
    let ends_in_last_row = |item: &&GridItem| item.row_indexes.end == last_row_end;
    // VIPER-PATCH(layout-float-alias): the alias.
    let position = |item: &GridItem, baseline: Option<LayoutFloat>| item.y_position + baseline.unwrap_or(item.height);
    let last_group = items.iter().filter(ends_in_last_row).find(|item| item.participates_in_last_baseline_alignment());
    let first_group = || items.iter().filter(starts_in_last_row).find(|item| item.participates_in_baseline_alignment());
    let grid_order = |item: &&GridItem| (item.row_indexes.end, item.column_indexes.end);
    let in_last_row = || items.iter().filter(ends_in_last_row);
    let with_baseline = || in_last_row().filter(|item| item.final_baselines.last.is_some()).max_by_key(grid_order);
    if let Some(item) = last_group {
        Some(position(item, item.final_baselines.last))
    } else if let Some(item) = first_group() {
        Some(position(item, item.final_baselines.first))
    } else {
        let item = with_baseline().or_else(|| items.iter().max_by_key(grid_order))?;
        Some(position(item, item.final_baselines.last))
    }
}

// VIPER-PATCH(last-baseline): `justify-self: last baseline` groups (CSS Box Alignment 3 §6.4, §9.1 to §9.3).
/// The inline-axis shims of the items. Items with `justify-self: last baseline` whose areas end in one column share
/// a group; their baselines across the column are synthesized at their border boxes' left edges (the line-under
/// edge of the axis-compatible writing mode), so the group lines those edges up and takes its fallback alignment,
/// `safe self-end`. `end_aligned_x` lays an item out end-aligned and returns its border box's left edge: the group's
/// edge is the leftmost (the rightmost in right-to-left grids), and each item's shim is its distance from there.
fn justify_last_baseline_shims(
    items: &mut [GridItem],
    direction: Direction,
    // VIPER-PATCH(layout-float-alias): the alias.
    mut end_aligned_x: impl FnMut(usize, &mut GridItem) -> LayoutFloat,
) -> Vec<Line<LayoutFloat>> {
    let mut shims = Vec::new();
    shims.resize(items.len(), Line { start: 0.0, end: 0.0 });
    // VIPER-PATCH(layout-float-alias): the alias.
    let participants: Vec<(usize, u16, LayoutFloat)> = items
        .iter_mut()
        .enumerate()
        .filter(|(_, item)| item.participates_in_inline_last_baseline_alignment())
        .map(|(index, item)| (index, item.column_indexes.end, end_aligned_x(index, item)))
        .collect();
    for &(index, column_end, x) in &participants {
        let group = participants.iter().filter(|other| other.1 == column_end).map(|other| other.2);
        shims[index] = if direction.is_rtl() {
            Line { start: group.fold(x, f32_max) - x, end: 0.0 }
        } else {
            Line { start: 0.0, end: x - group.fold(x, f32_min) }
        };
    }
    shims
}
