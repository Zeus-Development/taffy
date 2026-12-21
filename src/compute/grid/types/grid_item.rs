//! Contains GridItem used to represent a single grid item during layout
use super::GridTrack;
// VIPER-PATCH(scroll-last-baseline): the shared baseline code.
// VIPER-PATCH(aspect-ratio-limits): the limits through the ratio.
use crate::compute::common::aspect_ratio::transfer_limits;
use crate::compute::common::containment::last_baseline_at_margin_edge;
use crate::compute::common::sizing_keyword::{resolve_sizing_keyword, SizingKeywordResolution};
use crate::compute::grid::OriginZeroLine;
// VIPER-PATCH(subgrid-sizing): the absolute axis.
use crate::geometry::{AbsoluteAxis, AbstractAxis};
use crate::geometry::{Line, Point, Rect, Size};
use crate::style::{AlignItems, AlignSelf, AvailableSpace, Dimension, LengthPercentageAuto, Overflow};
// VIPER-PATCH(last-baseline): `Baselines` for the final baselines.
use crate::tree::{Baselines, LayoutPartialTree, LayoutPartialTreeExt, NodeId, OofCandidates, SizingMode};
use crate::util::sys::f32_max;
use crate::util::{MaybeMath, MaybeResolve, ResolveOrZero};
use crate::{AlignItemsKeyword, BoxSizing, GridItemStyle, LengthPercentage};
use core::ops::Range;
// VIPER-PATCH(layout-float-alias): the alias.
use crate::LayoutFloat;

/// The known_dimensions computed for a grid item for a given grid area size
#[derive(Debug, Clone, Copy)]
pub(in super::super) struct KnownDimensionsCacheEntry {
    /// The grid area size that `known_dimensions` was computed for
    // VIPER-PATCH(layout-float-alias): the alias.
    grid_area_size: Size<Option<LayoutFloat>>,
    /// The cached known_dimensions
    // VIPER-PATCH(layout-float-alias): the alias.
    known_dimensions: Size<Option<LayoutFloat>>,
}

/// Represents a single grid item
#[derive(Debug)]
pub(in super::super) struct GridItem {
    /// The id of the node that this item represents
    pub node: NodeId,

    /// The index of the item in the children array
    pub source_order: u16,

    /// The item's definite row-start and row-end, as resolved by the placement algorithm
    /// (in origin-zero coordinates). Set by the placement algorithm.
    pub row: Line<OriginZeroLine>,
    /// The items definite column-start and column-end, as resolved by the placement algorithm
    /// (in origin-zero coordinates). Set by the placement algorithm.
    pub column: Line<OriginZeroLine>,

    /// Is it a compressible replaced element?
    /// https://drafts.csswg.org/css-sizing-3/#min-content-zero
    pub is_compressible_replaced: bool,
    /// Whether the item is a replaced element. Such items are not stretched by `normal` alignment.
    pub is_replaced: bool,
    /// The item's overflow style
    pub overflow: Point<Overflow>,
    /// Whether the item's last baseline is its block-end margin edge
    // VIPER-PATCH(scroll-last-baseline): CSS Box Alignment 3 §9.1's legacy rule.
    pub last_baseline_at_margin_edge: bool,
    /// The item's box_sizing style
    pub box_sizing: BoxSizing,
    /// The item's size style
    pub size: Size<Dimension>,
    /// The item's min_size style
    pub min_size: Size<LengthPercentageAuto>,
    /// The item's max_size style
    pub max_size: Size<LengthPercentageAuto>,
    /// The item's aspect_ratio style
    pub aspect_ratio: Option<f32>,
    /// The item's padding style
    pub padding: Rect<LengthPercentage>,
    /// The item's border style
    pub border: Rect<LengthPercentage>,
    /// The item's margin style
    pub margin: Rect<LengthPercentageAuto>,
    /// The item's align_self property, or the parent's align_items property if it is `None`
    pub align_self: AlignSelf,
    /// The item's justify_self property, or the parent's justify_items property if it is `None`
    pub justify_self: AlignSelf,
    /// The items first baseline (horizontal)
    // VIPER-PATCH(layout-float-alias): the alias.
    pub baseline: Option<LayoutFloat>,
    /// Shim for baseline alignment that acts like an extra top margin
    /// TODO: Support last baseline and vertical text baselines
    // VIPER-PATCH(layout-float-alias): the alias.
    pub baseline_shim: LayoutFloat,
    // VIPER-PATCH(last-baseline): the last-baseline counterparts of `baseline` and `baseline_shim`.
    /// The distance from the item's last baseline to its margin box's bottom edge, measured while the rows are sized
    // VIPER-PATCH(layout-float-alias): the alias.
    pub last_baseline_descent: LayoutFloat,
    /// Shim for last-baseline alignment that acts like an extra bottom margin
    // VIPER-PATCH(layout-float-alias): the alias.
    pub last_baseline_shim: LayoutFloat,
    /// The item's first and last baselines from its final layout, from its border box's top edge. Used to compute
    /// the container's last baseline.
    pub final_baselines: Baselines,

    /// The item's definite row-start and row-end (same as `row` field, except in a different coordinate system)
    /// (as indexes into the Vec<GridTrack> stored in a grid's AbstractAxisTracks)
    pub row_indexes: Line<u16>,
    /// The items definite column-start and column-end (same as `column` field, except in a different coordinate system)
    /// (as indexes into the Vec<GridTrack> stored in a grid's AbstractAxisTracks)
    pub column_indexes: Line<u16>,

    /// Whether the item crosses a flexible row
    pub crosses_flexible_row: bool,
    /// Whether the item crosses a flexible column
    pub crosses_flexible_column: bool,
    /// Whether the item crosses a intrinsic row
    pub crosses_intrinsic_row: bool,
    /// Whether the item crosses a intrinsic column
    pub crosses_intrinsic_column: bool,

    // Caches for intrinsic size computation. These caches are only valid for a single run of the track-sizing algorithm.
    /// Cache for the known_dimensions input to intrinsic sizing computation
    // VIPER-PATCH(layout-float-alias): the alias.
    pub grid_area_size_cache: Option<Size<Option<LayoutFloat>>>,
    /// Cache for the known_dimensions passed to the child when computing its intrinsic contributions, stored along with
    /// the grid area size it was computed for. Must be cleared whenever `baseline_shim` changes.
    pub known_dimensions_cache: Option<KnownDimensionsCacheEntry>,
    /// Cache for the min-content size
    // VIPER-PATCH(layout-float-alias): the alias.
    pub min_content_contribution_cache: Size<Option<LayoutFloat>>,
    /// Cache for the minimum contribution
    // VIPER-PATCH(layout-float-alias): the alias.
    pub minimum_contribution_cache: Size<Option<LayoutFloat>>,
    /// Cache for the max-content size
    // VIPER-PATCH(layout-float-alias): the alias.
    pub max_content_contribution_cache: Size<Option<LayoutFloat>>,

    /// Final y position. Used to compute baseline alignment for the container.
    // VIPER-PATCH(layout-float-alias): the alias.
    pub y_position: LayoutFloat,
    /// Final height. Used to compute baseline alignment for the container.
    // VIPER-PATCH(layout-float-alias): the alias.
    pub height: LayoutFloat,

    /// Out-of-flow candidates bubbled out of this item's subtree (anchors relative to the
    /// container's border box)
    pub oof_candidates: OofCandidates,

    /// Whether the item sizes the tracks of each axis: not in an axis a subgrid item subgrids, whose items size the
    /// tracks in its place, and in only those axes for one of those items (CSS Grid 2 section 9)
    // VIPER-PATCH(subgrid-sizing): the field.
    pub sizes_tracks: Size<bool>,
    /// The extra margin an item of a subgrid has as it sizes this grid's tracks: the subgrid's margin, border and
    /// padding at the item's edges at the subgrid's, and half the difference of its gaps at the others
    // VIPER-PATCH(subgrid-sizing): the field.
    pub subgrid_margin: Rect<LayoutFloat>,
    /// The size of the item's area in each axis, when it is not its tracks': an item of a subgrid of one axis is
    /// measured in its own tracks of the other (CSS Grid 2 section 12.1), whatever its tracks there in this grid
    // VIPER-PATCH(subgrid-own-tracks): the field.
    pub own_area: Size<Option<LayoutFloat>>,
}

impl GridItem {
    /// Create a new item from its style. Its placement (`row`/`column`) is filled in by the placement algorithm.
    pub fn new_with_style_and_order<S: GridItemStyle>(
        node: NodeId,
        style: S,
        parent_align_items: AlignItems,
        parent_justify_items: AlignItems,
        source_order: u16,
    ) -> Self {
        const UNPLACED: Line<OriginZeroLine> = Line { start: OriginZeroLine(0), end: OriginZeroLine(0) };
        GridItem {
            node,
            source_order,
            row: UNPLACED,
            column: UNPLACED,
            is_compressible_replaced: style.is_compressible_replaced(),
            is_replaced: style.is_replaced(),
            overflow: style.overflow(),
            // VIPER-PATCH(scroll-last-baseline): CSS Box Alignment 3 §9.1's legacy rule.
            last_baseline_at_margin_edge: last_baseline_at_margin_edge(&style),
            box_sizing: style.box_sizing(),
            size: style.size(),
            min_size: style.min_size(),
            max_size: style.max_size(),
            aspect_ratio: style.aspect_ratio(),
            padding: style.padding(),
            border: style.border(),
            margin: style.margin(),
            align_self: style.align_self().unwrap_or(parent_align_items),
            justify_self: style.justify_self().unwrap_or(parent_justify_items),
            baseline: None,
            baseline_shim: 0.0,
            // VIPER-PATCH(last-baseline): set while the rows are sized and the items laid out.
            last_baseline_descent: 0.0,
            last_baseline_shim: 0.0,
            final_baselines: Baselines::NONE,
            row_indexes: Line { start: 0, end: 0 }, // Properly initialised later
            column_indexes: Line { start: 0, end: 0 }, // Properly initialised later
            crosses_flexible_row: false,            // Properly initialised later
            crosses_flexible_column: false,         // Properly initialised later
            crosses_intrinsic_row: false,           // Properly initialised later
            crosses_intrinsic_column: false,        // Properly initialised later
            grid_area_size_cache: None,
            min_content_contribution_cache: Size::NONE,
            max_content_contribution_cache: Size::NONE,
            known_dimensions_cache: None,
            minimum_contribution_cache: Size::NONE,
            y_position: 0.0,
            height: 0.0,
            oof_candidates: OofCandidates::NONE,
            // VIPER-PATCH(subgrid-sizing): a plain item's.
            sizes_tracks: Size { width: true, height: true },
            subgrid_margin: Rect::ZERO,
            // VIPER-PATCH(subgrid-own-tracks): a plain item's.
            own_area: Size::NONE,
        }
    }

    /// Whether the item has an auto margin in the block axis
    #[inline(always)]
    pub fn has_auto_block_margin(&self) -> bool {
        self.margin.top.is_auto() || self.margin.bottom.is_auto()
    }

    /// Whether the item's block size depends on the size of its row(s), creating a cyclic
    /// dependency with baseline alignment (which affects row sizing). Per
    /// <https://www.w3.org/TR/css-grid-1/#row-align> such items do not participate in baseline
    /// alignment and are aligned using their fallback alignment instead.
    #[inline(always)]
    pub fn has_cyclic_block_size_dependency(&self) -> bool {
        self.size.height.0.uses_percentage() && (self.crosses_intrinsic_row || self.crosses_flexible_row)
    }

    // VIPER-PATCH(grid-size-rerun-columns): an item whose min-content width can change once the rows are sized.
    /// Whether the item's min-content contribution to its columns can depend on its rows' sizes: it crosses an
    /// intrinsic column, has a preferred aspect ratio, and its height, minimum height or maximum height is a
    /// percentage, which resolves against its grid area once the rows are sized (CSS Grid 2 section 12.1, step 3).
    #[inline(always)]
    pub fn inline_contribution_reads_rows(&self) -> bool {
        self.crosses_intrinsic_column
            && self.aspect_ratio.is_some()
            && (self.size.height.0.uses_percentage()
                || self.min_size.height.0.uses_percentage()
                || self.max_size.height.0.uses_percentage())
    }

    /// Returns true if the item participates in baseline alignment: it has `align-self: baseline`
    /// and neither of its block-axis margins are `auto`.
    /// See <https://www.w3.org/TR/css-align-3/#baseline-align-self>
    #[inline(always)]
    pub fn participates_in_baseline_alignment(&self) -> bool {
        self.align_self.keyword == AlignItemsKeyword::Baseline
            && !self.has_auto_block_margin()
            && !self.has_cyclic_block_size_dependency()
    }

    // VIPER-PATCH(last-baseline): items with `align-self: last baseline` form the last-baseline sharing group of the
    // row their grid area ends in (CSS Box Alignment 3 §9.3), on the same terms as first-baseline items.
    /// Returns true if the item participates in last-baseline alignment: it has `align-self: last baseline`
    /// and neither of its block-axis margins are `auto`.
    #[inline(always)]
    pub fn participates_in_last_baseline_alignment(&self) -> bool {
        self.align_self.keyword == AlignItemsKeyword::LastBaseline
            && !self.has_auto_block_margin()
            && !self.has_cyclic_block_size_dependency()
    }

    // VIPER-PATCH(last-baseline): the inline-axis counterpart, for `justify-self: last baseline`.
    /// Returns true if the item participates in last-baseline alignment in the inline axis: it has
    /// `justify-self: last baseline` and neither of its inline-axis margins are `auto`.
    pub fn participates_in_inline_last_baseline_alignment(&self) -> bool {
        self.justify_self.keyword == AlignItemsKeyword::LastBaseline
            && !self.margin.left.is_auto()
            && !self.margin.right.is_auto()
    }

    /// This item's placement in the specified axis in OriginZero coordinates
    pub fn placement(&self, axis: AbstractAxis) -> Line<OriginZeroLine> {
        match axis {
            AbstractAxis::Block => self.row,
            AbstractAxis::Inline => self.column,
        }
    }

    /// This item's placement in the specified axis as GridTrackVec indices
    pub fn placement_indexes(&self, axis: AbstractAxis) -> Line<u16> {
        match axis {
            AbstractAxis::Block => self.row_indexes,
            AbstractAxis::Inline => self.column_indexes,
        }
    }

    /// Returns a range which can be used as an index into the GridTrackVec in the specified axis
    /// which will produce a sub-slice of covering all the tracks and lines that this item spans
    /// excluding the lines that bound it.
    pub fn track_range_excluding_lines(&self, axis: AbstractAxis) -> Range<usize> {
        let indexes = self.placement_indexes(axis);
        (indexes.start as usize + 1)..(indexes.end as usize)
    }

    /// Whether any track spanned by this item in the specified axis satisfies `predicate`
    pub fn spans_track_matching(
        &self,
        axis: AbstractAxis,
        axis_tracks: &[GridTrack],
        predicate: impl Fn(&GridTrack) -> bool,
    ) -> bool {
        axis_tracks[self.track_range_excluding_lines(axis)].iter().any(predicate)
    }

    /// Returns the number of tracks that this item spans in the specified axis
    pub fn span(&self, axis: AbstractAxis) -> u16 {
        match axis {
            AbstractAxis::Block => self.row.span(),
            AbstractAxis::Inline => self.column.span(),
        }
    }

    /// Returns the pre-computed value indicating whether the grid item crosses a flexible track in
    /// the specified axis
    pub fn crosses_flexible_track(&self, axis: AbstractAxis) -> bool {
        match axis {
            AbstractAxis::Inline => self.crosses_flexible_column,
            AbstractAxis::Block => self.crosses_flexible_row,
        }
    }

    /// Returns the pre-computed value indicating whether the grid item crosses an intrinsic track in
    /// the specified axis
    pub fn crosses_intrinsic_track(&self, axis: AbstractAxis) -> bool {
        match axis {
            AbstractAxis::Inline => self.crosses_intrinsic_column,
            AbstractAxis::Block => self.crosses_intrinsic_row,
        }
    }

    /// For an item spanning multiple tracks, the upper limit used to calculate its limited min-/max-content contribution is the
    /// sum of the fixed max track sizing functions of any tracks it spans, and is applied if it only spans such tracks.
    pub fn spanned_track_limit(
        &mut self,
        axis: AbstractAxis,
        axis_tracks: &[GridTrack],
        // VIPER-PATCH(layout-float-alias): the alias.
        axis_parent_size: Option<LayoutFloat>,
        resolve_calc_value: &dyn Fn(*const (), LayoutFloat) -> LayoutFloat,
    ) -> Option<LayoutFloat> {
        let spanned_tracks = &axis_tracks[self.track_range_excluding_lines(axis)];
        let tracks_all_fixed = spanned_tracks.iter().all(|track| {
            track.max_track_sizing_function.definite_limit(axis_parent_size, resolve_calc_value).is_some()
        });
        if tracks_all_fixed {
            // VIPER-PATCH(layout-float-alias): the alias.
            let limit: LayoutFloat = spanned_tracks
                .iter()
                .map(|track| {
                    track.max_track_sizing_function.definite_limit(axis_parent_size, resolve_calc_value).unwrap()
                })
                .sum();
            Some(limit)
        } else {
            None
        }
    }

    /// Similar to the spanned_track_limit, but excludes FitContent arguments from the limit.
    /// Used to clamp the automatic minimum contributions of an item
    pub fn spanned_fixed_track_limit(
        &mut self,
        axis: AbstractAxis,
        axis_tracks: &[GridTrack],
        // VIPER-PATCH(layout-float-alias): the alias.
        axis_parent_size: Option<LayoutFloat>,
        resolve_calc_value: &dyn Fn(*const (), LayoutFloat) -> LayoutFloat,
    ) -> Option<LayoutFloat> {
        let spanned_tracks = &axis_tracks[self.track_range_excluding_lines(axis)];
        let tracks_all_fixed = spanned_tracks.iter().all(|track| {
            track.max_track_sizing_function.definite_value(axis_parent_size, resolve_calc_value).is_some()
        });
        if tracks_all_fixed {
            // VIPER-PATCH(layout-float-alias): the alias.
            let limit: LayoutFloat = spanned_tracks
                .iter()
                .map(|track| {
                    track.max_track_sizing_function.definite_value(axis_parent_size, resolve_calc_value).unwrap()
                })
                .sum();
            Some(limit)
        } else {
            None
        }
    }

    /// Retrieve the known_dimensions for the given grid area size from the cache or compute them.
    /// The min-content and max-content contributions of an item are both computed from the same known_dimensions.
    #[inline(always)]
    fn known_dimensions_cached(
        &mut self,
        tree: &mut impl LayoutPartialTree,
        // VIPER-PATCH(layout-float-alias): the alias.
        grid_area_size: Size<Option<LayoutFloat>>,
    ) -> Size<Option<LayoutFloat>> {
        if let Some(entry) = self.known_dimensions_cache {
            if entry.grid_area_size == grid_area_size {
                return entry.known_dimensions;
            }
        }
        let known_dimensions = self.known_dimensions(tree, grid_area_size);
        self.known_dimensions_cache = Some(KnownDimensionsCacheEntry { grid_area_size, known_dimensions });
        known_dimensions
    }

    /// Whether the given self-alignment stretches the item: `stretch`, or `normal` unless the item is replaced
    #[inline(always)]
    fn is_stretch_aligned(&self, alignment: AlignSelf) -> bool {
        match alignment.keyword {
            AlignItemsKeyword::Stretch => true,
            AlignItemsKeyword::Normal => !self.is_replaced,
            _ => false,
        }
    }

    /// Whether the item's box is its grid area less its margins in the axis: it has no size, minimum, maximum or
    /// aspect ratio of its own, it is stretched, and neither margin there is `auto`
    // VIPER-PATCH(subgrid-sizing): the method.
    pub fn fills_area(&self, axis: AbsoluteAxis) -> bool {
        let (size, min, max, alignment, margin) = match axis {
            AbsoluteAxis::Horizontal => (
                self.size.width,
                self.min_size.width,
                self.max_size.width,
                self.justify_self,
                Line { start: self.margin.left, end: self.margin.right },
            ),
            AbsoluteAxis::Vertical => (
                self.size.height,
                self.min_size.height,
                self.max_size.height,
                self.align_self,
                Line { start: self.margin.top, end: self.margin.bottom },
            ),
        };
        size.is_auto()
            && min.is_auto()
            && max.is_auto()
            && self.aspect_ratio.is_none()
            && self.is_stretch_aligned(alignment)
            && !margin.start.is_auto()
            && !margin.end.is_auto()
    }

    /// Compute the known_dimensions to be passed to the child sizing functions
    /// The key thing that is being done here is applying stretch alignment, which is necessary to
    /// allow percentage sizes further down the tree to resolve properly in some cases
    // VIPER-PATCH(subgrid-own-tracks): for a subgrid item's box too.
    pub(in super::super) fn known_dimensions(
        &self,
        tree: &mut impl LayoutPartialTree,
        // VIPER-PATCH(layout-float-alias): the alias.
        grid_area_size: Size<Option<LayoutFloat>>,
    ) -> Size<Option<LayoutFloat>> {
        let margins = self.margins_axis_sums_with_baseline_shims(grid_area_size.width, tree);

        let aspect_ratio = self.aspect_ratio;
        // CSS resolves percentage padding and border against the inline size of the containing
        // block. For a grid item under intrinsic measurement, that inline-size basis is the grid
        // area's width when it is definite.
        // Spec:
        // https://www.w3.org/TR/css-grid-1/#item-margins
        // https://www.w3.org/TR/CSS22/box.html#padding-properties
        let padding = self.padding.resolve_or_zero(grid_area_size.width, |val, basis| tree.calc(val, basis));
        let border = self.border.resolve_or_zero(grid_area_size.width, |val, basis| tree.calc(val, basis));
        let padding_border_size = (padding + border).sum_axes();
        let box_sizing_adjustment =
            if self.box_sizing == BoxSizing::ContentBox { padding_border_size } else { Size::ZERO };
        // VIPER-PATCH(aspect-ratio-limits): the size, which tells the axes the limits go into.
        let raw_size = self.size.maybe_resolve(grid_area_size, |val, basis| tree.calc(val, basis));
        let inherent_size = raw_size.maybe_apply_aspect_ratio(aspect_ratio).maybe_add(box_sizing_adjustment);
        // VIPER-PATCH(aspect-ratio-limits): the limits go through the ratio only into an axis whose size is `auto`,
        // so a `width: 100%; height: 100%; max-width: 100%` image item keeps its definite height (Chrome 158).
        let min_size = transfer_limits(
            self.min_size.maybe_resolve(grid_area_size, |val, basis| tree.calc(val, basis)),
            raw_size,
            aspect_ratio,
        )
        .maybe_add(box_sizing_adjustment)
        // The size of the item is floored by its padding and border
        .or(padding_border_size.map(Some))
        .maybe_max(padding_border_size);
        let max_size = transfer_limits(
            self.max_size.maybe_resolve(grid_area_size, |val, basis| tree.calc(val, basis)),
            raw_size,
            aspect_ratio,
        )
        .maybe_add(box_sizing_adjustment);

        let grid_area_minus_item_margins_size = grid_area_size.maybe_sub(margins).maybe_max(Size::ZERO);

        // If node is absolutely positioned and width is not set explicitly, then deduce it
        // from left, right and container_content_box if both are set.
        let width = inherent_size.width.or_else(|| {
            // A width that is a sizing keyword is not auto, so it does not stretch. The stretch
            // keyword resolves to an exact width; the others resolve during content measurement.
            if self.size.width.is_sizing_keyword() {
                return match resolve_sizing_keyword(
                    self.size.width,
                    grid_area_minus_item_margins_size.width,
                    grid_area_size.width,
                    |val, basis| tree.calc(val, basis),
                ) {
                    Some(SizingKeywordResolution::Exact(width)) => Some(width),
                    _ => None,
                };
            }

            // Apply width based on stretch alignment if:
            //  - Alignment style is "stretch" or "normal". Note that "normal" is treated as "stretch"
            //    here regardless of whether the item has a preferred size or aspect ratio in this axis,
            //    which differs from the rule used when the item is finally aligned (see `align_and_position_item`).
            //    Replaced elements are not stretched by "normal".
            //  - The node is not absolutely positioned
            //  - The node does not have auto margins in this axis.
            if !self.margin.left.is_auto() && !self.margin.right.is_auto() && self.is_stretch_aligned(self.justify_self)
            {
                return grid_area_minus_item_margins_size.width;
            }

            None
        });
        // Reapply aspect ratio after stretch and absolute position width adjustments
        let Size { width, height } =
            Size { width, height: inherent_size.height }.maybe_apply_aspect_ratio(aspect_ratio);

        let height = height.or_else(|| {
            // A height that is a sizing keyword is not auto, so it does not stretch. The stretch
            // keyword resolves to an exact height; the others resolve during content measurement.
            if self.size.height.is_sizing_keyword() {
                return match resolve_sizing_keyword(
                    self.size.height,
                    grid_area_minus_item_margins_size.height,
                    grid_area_size.height,
                    |val, basis| tree.calc(val, basis),
                ) {
                    Some(SizingKeywordResolution::Exact(height)) => Some(height),
                    _ => None,
                };
            }

            // Apply height based on stretch alignment if:
            //  - Alignment style is "stretch" or "normal" (see the note on width above)
            //  - The node is not absolutely positioned
            //  - The node does not have auto margins in this axis.
            if !self.margin.top.is_auto() && !self.margin.bottom.is_auto() && self.is_stretch_aligned(self.align_self) {
                return grid_area_minus_item_margins_size.height;
            }

            None
        });
        // Reapply aspect ratio after stretch and absolute position height adjustments
        let Size { width, height } = Size { width, height }.maybe_apply_aspect_ratio(aspect_ratio);

        // Clamp size by min and max width/height
        let Size { width, height } = Size { width, height }.maybe_clamp(min_size, max_size);

        Size { width, height }
    }

    /// Returns the grid area's size in the specified axis when every spanned track has a definite fixed size.
    ///
    /// During intrinsic sizing, percentages on grid items resolve against the size of the grid area,
    /// not the grid container. If the spanned tracks in an axis are not all definite yet, the grid
    /// area is still indefinite in that axis and percentage-dependent values must stay unresolved here.
    ///
    /// Spec:
    /// https://www.w3.org/TR/css-grid-1/#grid-item-sizing
    /// https://www.w3.org/TR/css-grid-1/#algo-overview
    ///
    /// Compute the available_space to be passed to the child sizing functions
    /// These are estimates based on either the max track sizing function or the provisional base size in the opposite
    /// axis to the one currently being sized.
    /// https://www.w3.org/TR/css-grid-1/#algo-overview
    pub fn grid_area_size(
        &self,
        axis: AbstractAxis,
        axis_tracks: &[GridTrack],
        other_axis_tracks: &[GridTrack],
        // VIPER-PATCH(layout-float-alias): the alias.
        available_space: Size<Option<LayoutFloat>>,
        get_track_size_estimate: impl Fn(&GridTrack, Option<LayoutFloat>) -> Option<LayoutFloat>,
        resolve_calc_value: &impl Fn(*const (), LayoutFloat) -> LayoutFloat,
    ) -> Size<Option<LayoutFloat>> {
        let mut size = Size::NONE;
        size.set(
            axis,
            axis_tracks[self.track_range_excluding_lines(axis)]
                .iter()
                .map(|track| {
                    let min_size = track
                        .min_track_sizing_function
                        .definite_value(available_space.get(axis), resolve_calc_value)?;
                    let max_size = track
                        .max_track_sizing_function
                        .definite_value(available_space.get(axis), resolve_calc_value)?;

                    if min_size == max_size {
                        Some(track.base_size)
                    } else {
                        None
                    }
                })
                // VIPER-PATCH(layout-float-alias): the alias.
                .sum::<Option<LayoutFloat>>(),
        );

        size.set(
            axis.other(),
            other_axis_tracks[self.track_range_excluding_lines(axis.other())]
                .iter()
                .map(|track| {
                    get_track_size_estimate(track, available_space.get(axis.other()))
                        .map(|size| size + track.content_alignment_adjustment)
                })
                // VIPER-PATCH(layout-float-alias): the alias.
                .sum::<Option<LayoutFloat>>(),
        );

        // VIPER-PATCH(subgrid-own-tracks): or its own.
        Size { width: self.own_area.width.or(size.width), height: self.own_area.height.or(size.height) }
    }

    /// Retrieve the available_space from the cache or compute them using the passed parameters
    pub fn grid_area_size_cached(
        &mut self,
        axis: AbstractAxis,
        axis_tracks: &[GridTrack],
        other_axis_tracks: &[GridTrack],
        // VIPER-PATCH(layout-float-alias): the alias.
        available_space: Size<Option<LayoutFloat>>,
        get_track_size_estimate: impl Fn(&GridTrack, Option<LayoutFloat>) -> Option<LayoutFloat>,
        resolve_calc_value: &impl Fn(*const (), LayoutFloat) -> LayoutFloat,
    ) -> Size<Option<LayoutFloat>> {
        self.grid_area_size_cache.unwrap_or_else(|| {
            let grid_area_size = self.grid_area_size(
                axis,
                axis_tracks,
                other_axis_tracks,
                available_space,
                get_track_size_estimate,
                resolve_calc_value,
            );
            self.grid_area_size_cache = Some(grid_area_size);
            grid_area_size
        })
    }

    /// Compute the item's resolved margins for size contributions. Horizontal percentage margins always resolve
    /// to zero if the container size is indefinite as otherwise this would introduce a cyclic dependency.
    #[inline(always)]
    pub fn margins_axis_sums_with_baseline_shims(
        &self,
        // VIPER-PATCH(layout-float-alias): the alias.
        inner_node_width: Option<LayoutFloat>,
        tree: &impl LayoutPartialTree,
        // VIPER-PATCH(layout-float-alias): the alias.
    ) -> Size<LayoutFloat> {
        // VIPER-PATCH(subgrid-sizing): the margins, to add the extra margin to.
        let margin = Rect {
            left: self.margin.left.resolve_or_zero(Some(0.0), |val, basis| tree.calc(val, basis)),
            right: self.margin.right.resolve_or_zero(Some(0.0), |val, basis| tree.calc(val, basis)),
            top: self.margin.top.resolve_or_zero(inner_node_width, |val, basis| tree.calc(val, basis))
                + self.baseline_shim,
            // VIPER-PATCH(last-baseline): the last-baseline shim, below.
            bottom: self.margin.bottom.resolve_or_zero(inner_node_width, |val, basis| tree.calc(val, basis))
                + self.last_baseline_shim,
        };
        // VIPER-PATCH(subgrid-sizing): and its extra margin as an item of a subgrid.
        (margin + self.subgrid_margin).sum_axes()
    }

    /// Compute the item's min content contribution from the provided parameters
    pub fn min_content_contribution(
        &mut self,
        axis: AbstractAxis,
        tree: &mut impl LayoutPartialTree,
        // VIPER-PATCH(layout-float-alias): the alias.
        grid_area_size: Size<Option<LayoutFloat>>,
        available_space: Size<Option<LayoutFloat>>,
    ) -> LayoutFloat {
        let known_dimensions = self.known_dimensions_cached(tree, grid_area_size);
        // If the item's size in the axis being measured is already known then that size is its contribution,
        // and we can avoid calling into the child entirely.
        if let Some(size) = known_dimensions.get(axis) {
            return size;
        }
        // The child sees the grid area as its containing block during intrinsic measurement, so
        // percentage box properties resolve against the grid area when that size is definite.
        // Spec:
        // https://www.w3.org/TR/css-grid-1/#grid-item-sizing
        // https://www.w3.org/TR/css-grid-1/#algo-overview
        tree.measure_child_size(
            self.node,
            known_dimensions,
            grid_area_size,
            self.keyword_adjusted_available_space(
                grid_area_size,
                self.available_space_minus_margins(grid_area_size, available_space, tree).map(|opt| match opt {
                    Some(size) => AvailableSpace::Definite(size),
                    None => AvailableSpace::MinContent,
                }),
                tree,
            ),
            SizingMode::InherentSize,
            axis.as_abs_naive(),
            Line::FALSE,
        )
    }

    /// Retrieve the item's min content contribution from the cache or compute it using the provided parameters
    #[inline(always)]
    pub fn min_content_contribution_cached(
        &mut self,
        axis: AbstractAxis,
        tree: &mut impl LayoutPartialTree,
        // VIPER-PATCH(layout-float-alias): the alias.
        grid_area_size: Size<Option<LayoutFloat>>,
        available_space: Size<Option<LayoutFloat>>,
    ) -> LayoutFloat {
        self.min_content_contribution_cache.get(axis).unwrap_or_else(|| {
            let size = self.min_content_contribution(axis, tree, grid_area_size, available_space);
            self.min_content_contribution_cache.set(axis, Some(size));
            size
        })
    }

    /// Compute the item's max content contribution from the provided parameters
    pub fn max_content_contribution(
        &mut self,
        axis: AbstractAxis,
        tree: &mut impl LayoutPartialTree,
        // VIPER-PATCH(layout-float-alias): the alias.
        grid_area_size: Size<Option<LayoutFloat>>,
        available_space: Size<Option<LayoutFloat>>,
    ) -> LayoutFloat {
        let known_dimensions = self.known_dimensions_cached(tree, grid_area_size);
        // If the item's size in the axis being measured is already known then that size is its contribution,
        // and we can avoid calling into the child entirely.
        if let Some(size) = known_dimensions.get(axis) {
            return size;
        }
        // See the min-content path above. Max-content measurement uses the same containing-block
        // basis so percentage-dependent item geometry is measured from the grid area rather than
        // from the container.
        tree.measure_child_size(
            self.node,
            known_dimensions,
            grid_area_size,
            self.keyword_adjusted_available_space(
                grid_area_size,
                self.available_space_minus_margins(grid_area_size, available_space, tree).map(|opt| match opt {
                    Some(size) => AvailableSpace::Definite(size),
                    None => AvailableSpace::MaxContent,
                }),
                tree,
            ),
            SizingMode::InherentSize,
            axis.as_abs_naive(),
            Line::FALSE,
        )
    }

    /// Subtract the item's margins (and baseline shim) from the definite axes of the space available
    /// to the item's margin box, giving the available space that is passed to the item.
    /// As when the item is laid out into its final position, margins resolve against the width
    /// of the grid area and `auto` margins are treated as zero.
    #[inline(always)]
    fn available_space_minus_margins(
        &self,
        // VIPER-PATCH(layout-float-alias): the alias.
        grid_area_size: Size<Option<LayoutFloat>>,
        available_space: Size<Option<LayoutFloat>>,
        tree: &impl LayoutPartialTree,
        // VIPER-PATCH(layout-float-alias): the alias.
    ) -> Size<Option<LayoutFloat>> {
        if available_space.width.is_none() && available_space.height.is_none() {
            return available_space;
        }
        let margin = self.margin.resolve_or_zero(grid_area_size.width, |val, basis| tree.calc(val, basis));
        // VIPER-PATCH(subgrid-sizing): and its extra margin as an item of a subgrid.
        let margin = margin + self.subgrid_margin;
        Size {
            width: available_space.width.map(|width| f32_max(width - margin.horizontal_axis_sum(), 0.0)),
            height: available_space
                .height
                // VIPER-PATCH(last-baseline): less the last-baseline shim too.
                .map(|height| {
                    f32_max(height - margin.vertical_axis_sum() - self.baseline_shim - self.last_baseline_shim, 0.0)
                }),
        }
    }

    /// Override the available space in each axis whose size style is a sizing keyword that
    /// measures the item under a specific available space constraint
    /// (min-content, max-content, fit-content, fit-content(...))
    fn keyword_adjusted_available_space(
        &self,
        // VIPER-PATCH(layout-float-alias): the alias.
        grid_area_size: Size<Option<LayoutFloat>>,
        available_space: Size<AvailableSpace>,
        tree: &impl LayoutPartialTree,
    ) -> Size<AvailableSpace> {
        if !self.size.width.is_sizing_keyword() && !self.size.height.is_sizing_keyword() {
            return available_space;
        }
        let margins = self.margins_axis_sums_with_baseline_shims(grid_area_size.width, tree);
        let mut adjusted = available_space;
        for axis in [AbstractAxis::Inline, AbstractAxis::Block] {
            let size_style = self.size.get(axis);
            if !size_style.is_sizing_keyword() {
                continue;
            }
            let stretch_size = grid_area_size.get(axis).maybe_sub(margins.get(axis)).maybe_max(0.0);
            if let Some(SizingKeywordResolution::Measure(available)) =
                resolve_sizing_keyword(size_style, stretch_size, grid_area_size.get(axis), |val, basis| {
                    tree.calc(val, basis)
                })
            {
                adjusted.set(axis, available);
            }
        }
        adjusted
    }

    /// Retrieve the item's max content contribution from the cache or compute it using the provided parameters
    #[inline(always)]
    pub fn max_content_contribution_cached(
        &mut self,
        axis: AbstractAxis,
        tree: &mut impl LayoutPartialTree,
        // VIPER-PATCH(layout-float-alias): the alias.
        grid_area_size: Size<Option<LayoutFloat>>,
        available_space: Size<Option<LayoutFloat>>,
    ) -> LayoutFloat {
        self.max_content_contribution_cache.get(axis).unwrap_or_else(|| {
            let size = self.max_content_contribution(axis, tree, grid_area_size, available_space);
            self.max_content_contribution_cache.set(axis, Some(size));
            size
        })
    }

    /// The minimum contribution of an item is the smallest outer size it can have.
    /// Specifically:
    ///   - If the item’s computed preferred size behaves as auto or depends on the size of its containing block in the relevant axis:
    ///     Its minimum contribution is the outer size that would result from assuming the item’s used minimum size as its preferred size;
    ///   - Else the item’s minimum contribution is its min-content contribution.
    ///
    /// Because the minimum contribution often depends on the size of the item’s content, it is considered a type of intrinsic size contribution.
    /// See: https://www.w3.org/TR/css-grid-1/#min-size-auto
    pub fn minimum_contribution(
        &mut self,
        tree: &mut impl LayoutPartialTree,
        axis: AbstractAxis,
        axis_tracks: &[GridTrack],
        // VIPER-PATCH(layout-float-alias): the alias.
        grid_area_size: Size<Option<LayoutFloat>>,
        inner_node_size: Size<Option<LayoutFloat>>,
    ) -> LayoutFloat {
        let padding = self.padding.resolve_or_zero(grid_area_size.width, |val, basis| tree.calc(val, basis));
        let border = self.border.resolve_or_zero(grid_area_size.width, |val, basis| tree.calc(val, basis));
        let padding_border_size = (padding + border).sum_axes();
        let box_sizing_adjustment =
            if self.box_sizing == BoxSizing::ContentBox { padding_border_size } else { Size::ZERO };
        // VIPER-PATCH(grid-compressible-inline-only): a compressible replaced item's percentage width that its column
        // can't resolve yet is resolved against zero (CSS Sizing 3 section 5.2.2), never replaced by its height through
        // the ratio. Once the rows are sized (the column rerun of CSS Grid 2 section 12.1, step 3), a `width: 100%;
        // height: 100%` image's height is definite, and upstream took its width through the ratio as the column's
        // minimum: alone in a 140px grid, its 16:9 image made the column 442.44px, where Chrome 158 keeps 140px (Viper
        // issue #6470). The first column pass already gave zero, as its rows had no size.
        let compressible_percent = self.is_compressible_replaced
            && axis == AbstractAxis::Inline
            && grid_area_size.get(axis).is_none()
            && self.size.get(axis).into_raw().uses_percentage();
        let mut preferred = self.size.maybe_resolve(grid_area_size, |val, basis| tree.calc(val, basis));
        if compressible_percent {
            preferred.set(axis, self.size.get(axis).maybe_resolve(Some(0.0), |val, basis| tree.calc(val, basis)));
        } else {
            preferred = preferred.maybe_apply_aspect_ratio(self.aspect_ratio);
        }
        preferred
            .maybe_add(box_sizing_adjustment)
            .get(axis)
            .map(|size| {
                // A definite preferred size is clamped by the minimum and maximum sizes. For a compressible replaced
                // element, an indefinite percentage maximum size is resolved against zero.
                let min_size = self.min_size.get(axis);
                let max_size = self.max_size.get(axis);
                if min_size.is_auto() && max_size.is_auto() {
                    return size;
                }
                let basis = grid_area_size.get(axis);
                // VIPER-PATCH(grid-compressible-inline-only): only in the inline axis.
                let compressible = self.is_compressible_replaced && axis == AbstractAxis::Inline;
                let max_size_basis = if compressible { basis.or(Some(0.0)) } else { basis };
                let adjustment = box_sizing_adjustment.get(axis);
                let min_size = min_size.maybe_resolve(basis, |val, basis| tree.calc(val, basis));
                let max_size = max_size.maybe_resolve(max_size_basis, |val, basis| tree.calc(val, basis));
                size.maybe_clamp(min_size.maybe_add(adjustment), max_size.maybe_add(adjustment))
            })
            .or_else(|| {
                // A preferred size that is a sizing keyword other than `stretch` does not behave as auto,
                // so the minimum contribution is the min-content contribution.
                let size = self.size.get(axis);
                (size.is_sizing_keyword() && !size.is_stretch())
                    .then(|| self.min_content_contribution_cached(axis, tree, grid_area_size, grid_area_size))
            })
            .or_else(|| {
                // VIPER-PATCH(grid-transferred-min-not-specified): the axis's own minimum only. A minimum transferred
                // through the preferred aspect ratio from the other axis is not this axis's specified minimum (CSS
                // Sizing 4 sections 4.2 and 5.1), so its automatic minimum still applies: a replaced item at
                // `min-width: 0` keeps its content-based minimum height in its row.
                let min_size = self
                    .min_size
                    .maybe_resolve(grid_area_size.map(|size| size.unwrap_or(0.0)), |val, basis| tree.calc(val, basis));
                min_size.get(axis).map(|size| size + box_sizing_adjustment.get(axis))
            })
            .or_else(|| self.overflow.get(axis).maybe_into_automatic_min_size())
            .unwrap_or_else(|| {
                // Automatic minimum size. See https://www.w3.org/TR/css-grid-1/#min-size-auto

                // To provide a more reasonable default minimum size for grid items, the used value of its automatic minimum size
                // in a given axis is the content-based minimum size if all of the following are true:
                let item_axis_tracks = &axis_tracks[self.track_range_excluding_lines(axis)];

                // it is not a scroll container (handled above)

                // it spans at least one track in that axis whose min track sizing function is auto
                let spans_auto_min_track = item_axis_tracks
                    .iter()
                    .any(|track| track.min_track_sizing_function.behaves_as_auto(inner_node_size.get(axis)));

                // if it spans more than one track in that axis, none of those tracks are flexible
                let only_span_one_track = item_axis_tracks.len() == 1;
                let use_content_based_minimum = spans_auto_min_track
                    && (only_span_one_track
                        || !item_axis_tracks.iter().any(|track| track.max_track_sizing_function.is_fr()));

                // Otherwise, the automatic minimum size is zero, as usual.
                if use_content_based_minimum {
                    let mut minimum_contribution =
                        self.min_content_contribution_cached(axis, tree, grid_area_size, grid_area_size);

                    // If the item is a compressible replaced element, and has a definite preferred size or maximum size in the
                    // relevant axis, the size suggestion is capped by those sizes; for this purpose, any indefinite percentages
                    // in these sizes are resolved against zero (and considered definite).
                    // VIPER-PATCH(grid-compressible-inline-only): a replaced element's indefinite percentage height or
                    // maximum height does not compress its content-based minimum in the block axis, as Chrome, Safari and
                    // WPT's css-grid/grid-items/replaced-element-016 and -017 (tentative) have it, where CSS Sizing 3
                    // section 5.2.2 names both axes (https://github.com/w3c/csswg-drafts/issues/12133): a 26px grid's
                    // `auto` row holding a `height: 100%` image that fills a 300px column is the image's 77.88px.
                    if self.is_compressible_replaced && axis == AbstractAxis::Inline {
                        let size = self.size.get(axis).maybe_resolve(Some(0.0), |val, basis| tree.calc(val, basis));
                        let max_size =
                            self.max_size.get(axis).maybe_resolve(Some(0.0), |val, basis| tree.calc(val, basis));
                        minimum_contribution = minimum_contribution.maybe_min(size).maybe_min(max_size);
                    }

                    // The content-based minimum size is additionally clamped by the sum of any fixed max track sizing
                    // functions of the tracks the item spans. Note that this clamp does not apply to explicitly specified
                    // preferred or minimum sizes, and that the argument to fit-content() does not clamp the content-based
                    // minimum size in the same way as a fixed max track sizing function. The clamp is a stretch fit into
                    // the limit, so it does not shrink the item below its padding + border.
                    let limit =
                        self.spanned_fixed_track_limit(axis, axis_tracks, inner_node_size.get(axis), &|val, basis| {
                            tree.resolve_calc_value(val, basis)
                        });
                    minimum_contribution.maybe_min(limit.map(|limit| f32_max(limit, padding_border_size.get(axis))))
                } else {
                    0.0
                }
            })
    }

    /// Retrieve the item's minimum contribution from the cache or compute it using the provided parameters
    #[inline(always)]
    pub fn minimum_contribution_cached(
        &mut self,
        tree: &mut impl LayoutPartialTree,
        axis: AbstractAxis,
        axis_tracks: &[GridTrack],
        // VIPER-PATCH(layout-float-alias): the alias.
        grid_area_size: Size<Option<LayoutFloat>>,
        inner_node_size: Size<Option<LayoutFloat>>,
    ) -> LayoutFloat {
        self.minimum_contribution_cache.get(axis).unwrap_or_else(|| {
            let size = self.minimum_contribution(tree, axis, axis_tracks, grid_area_size, inner_node_size);
            self.minimum_contribution_cache.set(axis, Some(size));
            size
        })
    }
}
