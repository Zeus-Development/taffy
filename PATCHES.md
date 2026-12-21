# Viper's Taffy fork: patch ledger

This repository is a fork of [Taffy](https://github.com/DioxusLabs/taffy) kept
by the Viper project. Its `viper/*` branches carry a small set of patches on
top of exact Taffy release commits; `main` and every other branch are not
Viper's and follow their own history. Viper builds `taffy` from one exact
commit of a `viper/*` branch, through a Cargo `[patch.crates-io]` entry.

This file is the canonical ledger of those patches. It holds the verified
base, one row and one section per patch, the fork-side rebase procedure and
the rebase log. Viper's own record of the fork (how the pin moves, the gate
step that checks it, the cargo-deny source and the licence obligations) is
its ADR 0028, "The Taffy fork".

Base: eb6450694f33e2b7413e40677f230ff63f0fc194
Branch: viper/taffy-0.15.0

## Rules

- **Branches.** One long-lived branch per Taffy release,
  `viper/taffy-<version>`, created at the commit the published crate names.
  A `viper/*` branch is never force-pushed, and never deleted while any Viper
  revision pins a commit on it (a repository ruleset blocks both).
- **Markers.** Every changed hunk carries `VIPER-PATCH(<id>)` in a comment
  (`//` in Rust, `#` in TOML), with `<id>` matching `[a-z0-9-]+` and naming a
  row of the ledger below. The comment states the Chrome behaviour matched,
  or the problem fixed, and why upstream differs, with a specification or
  Chromium link where one exists. Every file that differs from the base,
  apart from this one, carries a marker. Viper's gate step `taffy-fork`
  fails when the marker ids in the pinned commit differ from the ledger ids,
  or when a changed file carries no marker.
- **Size.** Each patch is small (target at most 100 changed code lines) and
  self-contained, one commit per patch where possible.
- **Tests.** Every patch has tests in the fork (listed in its row) and a
  proof in Viper's gate: named Viper tests that must pass in the gate's run.
- **Upstream.** A generic patch may be offered upstream later; nothing goes
  to any DioxusLabs repository without the Viper owner's go-ahead for that
  specific draft.
- **Licences.** Taffy is MIT-licensed (`LICENSE`, copyright Visly Inc. and the
  Taffy Authors); patched files keep their notices, the licence
  file is unchanged, and each row names the licence of its change and the
  upstream code it is derived from.
- **Commits** use the Viper owner's GitHub noreply identity.

## Base

`viper/taffy-0.15.0` starts at Taffy commit
`eb6450694f33e2b7413e40677f230ff63f0fc194` ("Prepare for v0.15 release
(#1302)"). The published crate was verified against it on 2026-10-16:

| Crate | Published `.crate` SHA-256 (equals the crates.io index `cksum`) | `.cargo_vcs_info.json` | Sources compared with the commit |
| --- | --- | --- | --- |
| `taffy` 0.15.0 | `3c8480887e8803986d96a7173729565520d4bbb721ad6b7ad6941a22897207aa` | `sha1` `eb6450694f33e2b7413e40677f230ff63f0fc194`, `path_in_vcs` empty (the repository root) | identical: all 63 packaged files (`src/`, `examples/`, `README.md`); `Cargo.toml.orig` = the root `Cargo.toml`. Generated at packaging time and not compared: the normalized `Cargo.toml`, `Cargo.lock`, `.cargo_vcs_info.json`. The `include` list leaves out the rest of the repository, and `examples/parley`, a package of its own |

## Ledger

| Id | Reason | Register entry | Tests | Licence and upstream attribution | Upstream status |
| --- | --- | --- | --- | --- | --- |
| `grid-fr-carry` | fr tracks sized in layout units with Blink's carried remainder (`ExpandFlexibleTracks`) | `adr:layout-grid-fr-remainder` | fork: `tests/viper_patches.rs` `fr_tracks_carry_their_remainder`, `fr_tracks_never_sum_to_more_than_the_container`; Viper: `viper-layout::grid fr_tracks_carry_their_remainder_as_blink_does` | MIT (Viper's own change; the rule follows Chromium's BSD-licensed `grid_track_sizing_algorithm.cc`, no code copied) | candidate; never offered without the owner |
| `grid-baseline-margin` | a baseline-aligned grid item's used margin is its own, without the baseline shim | `adr:layout-grid-baseline-margin` | fork: `a_baseline_aligned_grid_item_keeps_its_own_margin`; Viper: `viper-layout::alignment a_baseline_aligned_grid_items_margin_is_its_own` | MIT (Viper's own change) | candidate; never offered without the owner |
| `flex-aspect-ratio` | a flex item's automatic sizes follow its aspect ratio from its used main size and from a definite cross size, in the `box-sizing` box | `adr:layout-flex-aspect-ratio` | fork: `a_flexed_items_cross_size_follows_its_ratio`, `a_stretched_cross_size_goes_through_the_ratio_in_the_content_box`, `a_columns_stretched_width_goes_through_the_ratio_in_the_content_box`, `an_aspect_ratio_item_grows_to_its_content_unless_its_minimum_is_set`; Viper: `viper-layout::flex_grid flex_items_size_through_their_aspect_ratio_in_their_box_sizing_box` | MIT; its first commit is the `src/compute/flexbox.rs` change of upstream commit `eb2c9e1a69e9bf79870758535c2920ccbcee4961` by Nico Burns, taken unchanged apart from the markers; its second is Viper's | candidate; never offered without the owner (the upstream part is upstream's own work in progress) |
| `last-baseline` | `last baseline` in `align-items`, `align-self`, `justify-items` and `justify-self` of flex and grid items; block, flex and grid containers report their last baselines | `adr:layout-last-baseline` | fork: `flex_items_align_on_their_last_baselines`, `grid_items_align_on_their_last_baselines`, `a_flex_container_reports_its_last_lines_baseline`, `a_grid_container_reports_its_last_rows_baseline`, `an_item_without_a_baseline_synthesizes_its_last_baseline`, `first_and_last_baseline_items_form_separate_groups`, `a_containers_last_baseline_comes_from_its_last_item_that_has_one`, `grid_items_justify_on_their_last_baselines_by_column`, `flex_column_items_align_on_synthesized_last_baselines`, and the parser tests in `src/style/alignment.rs`; Viper: `viper-layout::alignment flex_and_grid_items_align_on_their_last_baselines` | MIT; adapted from upstream work in progress by Nico Burns (Taffy's maintainer), commits `2d469f25069288b023717e112dc7f4423bf6d0ad` ("Output last baselines from all built-in layout algorithms") and `bbea180faea4baa11d66b64e6fbd1b837d619829` to `7846613e2c27538ff5b586dafc0e5673d0986c85` (last-baseline alignment), attribution kept; re-applied on 0.15.0 with Viper's changes | candidate; never offered without the owner |
| `size-containment` | size and inline-size containment: `Contain::SIZE`, `Contain::INLINE_SIZE` and `contain: strict`; a box sized as if it had no content in its contained axes, then its content laid out in that size, in the block, flexbox, grid and leaf algorithms (CSS Containment 2 §3.1, §3.2) | none (no register entry existed) | fork: `a_size_contained_block_is_as_high_as_if_it_were_empty`, `a_size_contained_flex_item_has_no_content_size`, `an_inline_size_contained_box_lays_its_content_out_in_its_empty_width`, `a_size_contained_grid_keeps_its_explicit_tracks`, `a_size_contained_leaf_is_measured_only_in_its_contained_size`, `a_size_contained_boxs_fixed_height_is_a_percentage_basis`, and `parse_contain` in `src/style/mod.rs`; Viper: `viper-layout::containment size_and_inline_size_containment_size_boxes_as_if_empty` | MIT (Viper's own change) | candidate; never offered without the owner |
| `scroll-last-baseline` | `CoreStyle::baseline_source` and `CoreStyle::is_block_container`; a block container that is a block-axis scroll container with `baseline-source: auto` has its last baseline at its block-end margin edge (CSS Box Alignment 3 §9.1) | `adr:layout-scroll-last-baseline` | fork: `a_clipping_blocks_last_baseline_is_its_bottom_margin_edge`, `a_containers_last_baseline_can_be_its_clipping_childs_margin_edge`; Viper: `viper-layout::containment a_scroll_containers_last_baseline_is_its_bottom_margin_edge` | MIT (Viper's own change) | candidate; never offered without the owner |
| `layout-float-alias` | every layout number (computed sizes, positions, offsets, baselines, the available space, known and intrinsic sizes, track sizes and offsets, float segments, scrollable overflow, cache entries) has the type of one alias, `LayoutFloat = f32`, exported at the crate root and in the prelude; style values stay `f32`. Mechanical; behaviour-free; prepares `layout-f64` | `adr:layout-length-cap` (prepares it; later tasks close it) | fork: `layout_numbers_are_the_alias`, `layout_sums_are_still_f32_sums` (since `layout-f64`: `layout_sums_are_exact_beyond_f32`), and the whole suite unchanged; Viper: `viper-layout::api taffy_layout_numbers_are_the_alias` | MIT (Viper's own change) | candidate; never offered without the owner |
| `layout-f64` | the alias becomes `LayoutFloat = f64`: layout arithmetic (sums, positions, offsets, the available space, track sizes, cache keys) is exact for every multiple of 1/64 px up to 2^46; style values stay `f32` and widen exactly where they are resolved; a percentage and a size through an aspect ratio stay upstream's single-precision products, widened; the `grid-fr-carry` loop stays single-precision | `adr:layout-length-cap` (Viper closes it with its own clamp removal) | fork: `layout_numbers_are_the_alias`, `layout_sums_are_exact_beyond_f32`, `many_children_sum_exactly_in_layout_units`, `a_size_through_an_aspect_ratio_is_a_single_precision_product`, and the whole suite unchanged; Viper: `viper-layout::api taffy_layout_numbers_are_the_alias` | MIT (Viper's own change) | candidate; never offered without the owner |
| `subgrid-placement` | subgrids (CSS Grid 2 section 9): `GridContainerStyle::grid_template_subgrid` (a `Style` field) says whether an axis is subgridded; a parent grid gives each subgrid item its spanned tracks' used sizes and their line names through `LayoutGridContainer::set_subgrid_tracks` around the item's final layout; in a subgridded axis the subgrid's explicit tracks are exactly those, its lines carry the parent's names beside its own, its items are clamped into the span, and it is stretched with its sizes ignored. Its items size the parent's tracks through `subgrid-sizing` | `adr:layout-subgrid` (its placement part; V13b-2f3b closes it) | fork: `subgrid::a_subgrids_columns_are_its_parents`, `a_subgrids_edge_items_keep_clear_of_its_margin_border_and_padding`, `a_subgrids_items_are_placed_by_the_parents_and_its_own_line_names`, `an_item_beyond_the_subgrids_span_is_clamped_into_it`, `a_subgrids_rows_are_its_parents`, `a_right_to_left_subgrid_takes_its_parents_columns_in_reverse`, `a_nested_subgrid_takes_the_outer_grids_tracks`, `a_subgrid_outside_a_grid_has_implicit_tracks`, `a_right_to_left_parent_gives_a_left_to_right_subgrid_its_columns_in_reverse`, `a_right_to_left_parent_gives_a_right_to_left_subgrid_its_columns_in_order`, `a_right_to_left_subgrids_start_edge_is_its_right_edge`, `a_subgrid_is_stretched_in_its_subgridded_axis_whatever_its_aspect_ratio`, `a_subgrids_gutters_take_the_parents_distributed_space_exactly`, `items_before_or_overflowing_the_subgrids_span_are_clamped_into_it`; Viper: `viper-layout::subgrid a_subgrids_columns_and_line_names_are_its_parents` | MIT (Viper's own change, from the specification; no browser source read) | candidate; never offered without the owner |
| `subgrid-sizing` | a subgrid's items size its parent's tracks (CSS Grid 2 section 9): the subgrid is empty for sizing in its subgridded axes, and its items, each with extra margins (the subgrid's margin, border and padding at its edge lines and half its gap's difference from the parent's at the others, adding up through nested subgrids), take part in the parent's track sizing in its place; `GridContainerStyle::gap_normal` says whether a subgrid's gap is `normal`, the parent's; a subgrid's own gap narrows or widens the parent's gutters about their centres | `adr:layout-subgrid` (V13b-2f3b closes it) | fork: `subgrid::a_subgrids_items_size_its_parents_tracks`, `a_subgrids_edges_are_extra_margin_on_its_edge_items`, `a_subgrids_own_gap_keeps_the_parents_gutters_centred`, `half_a_subgrids_gap_difference_is_extra_margin_on_its_items`, `a_nested_subgrids_items_size_the_outer_grids_tracks`, `a_subgrids_items_size_its_parents_rows`, `a_subgrids_normal_gap_is_its_parents`, `a_column_subgrids_item_shares_no_baseline_with_the_parents_row`, `a_right_to_left_subgrids_items_size_the_parents_columns_in_reverse`; Viper: `viper-layout::subgrid` | MIT (Viper's own change, from the specification; no browser source read) | candidate; never offered without the owner |
| `subgrid-own-tracks` | the items of a subgrid of one axis are measured in its own tracks of the other (CSS Grid 2 section 12.1): once the parent has sized its tracks of that axis, the subgrid sizes its own tracks there in its box with its items, and each item's area there is its own tracks' span; the parent sizes its other tracks with the items in those areas, and re-checks its columns with them | `adr:layout-subgrid-partial` (V13b-2f3c narrows it) | fork: `subgrid::a_row_subgrids_items_size_the_parents_rows_in_their_own_columns`, `a_column_subgrids_items_size_the_parents_columns_in_their_own_rows`, `a_row_subgrids_item_is_measured_in_its_own_column`, `a_row_subgrids_item_is_measured_in_its_one_own_column`, `a_row_subgrids_item_is_measured_in_its_own_box`, `a_column_subgrids_items_size_the_parents_columns_in_their_own_rows_of_a_fixed_row`, `a_column_subgrid_aligned_to_the_start_of_its_row_measures_its_items_in_its_own_height`, `a_right_to_left_column_subgrids_items_size_the_parents_columns_in_their_own_rows`, `a_row_subgrids_aspect_ratio_does_not_narrow_its_items`, `a_row_subgrid_inside_a_subgrid_of_both_axes_measures_its_items_in_its_own_columns`, `a_column_subgrid_inside_a_row_subgrid_measures_its_items_in_its_own_rows`; Viper: `viper-layout::subgrid` | MIT (Viper's own change, from the specification; no browser source read) | candidate; never offered without the owner |
| `float-beside-earlier-float` | a float that starts beside an earlier, shorter float and reaches below the float context's last segment is recorded down to its own bottom (`FloatContext::place_floated_box`): a segment from the last segment's end to the float's bottom, with no float on the other side (CSS 2.1 §9.5, §9.5.1) | none (no register entry existed; Viper issue #1128) | fork: `float_beside_earlier_float::a_float_on_the_other_side_keeps_its_part_below_the_shorter_float`, `a_float_on_the_same_side_keeps_its_part_below_the_shorter_float`, `the_part_below_has_no_inset_on_the_other_side`, `a_cleared_formatting_context_goes_below_the_taller_float`, `a_cleared_flow_root_beside_a_hanging_float_goes_below_the_taller_float`, `a_flow_root_beside_a_hanging_float_stays_beside_the_taller_float`; Viper: `viper-layout::floats a_cleared_table_beside_a_hanging_float_goes_below_the_taller_float` | MIT; the Viper owner's own fix, commit `169e636d91f35aa11020634761b67972801aa460` of this fork's branch `fix-float-tail-below-earlier-floats` (upstream PR #1212), adapted: the new segment has no inset on the float's other side | offered upstream as PR #1212 (open; upstream issue #1211) |
| `shrink-to-fit-percentages` | a float with `width: auto`, whose width comes from its content, resolves its children's percentage sizes and padding against that width once it is known, not as `auto` (CSS Sizing 3 §5.2.1) | none (no register entry existed; Viper issue #981, L1-FLOATS-2) | fork: `shrink_to_fit_percentages::a_percentage_child_of_a_float_is_its_share_of_the_floats_width`, `a_percentage_padding_widens_a_content_box_child_of_a_float`; Viper: `viper-layout::float_rules a_percentage_child_of_a_shrink_to_fit_float_is_half_its_width` | MIT (Viper's own change, from the specification; no browser source read) | candidate; never offered without the owner |
| `indefinite-calc-percentage` | a `calc()` length-percentage (padding, border, margin, gap) whose percentage basis is indefinite resolves with its percentage taken as zero, its lengths kept, where upstream dropped the whole `calc()` (CSS Sizing 3 §5.2.1) | none (no register entry existed; Viper issue #983, L1-CAPTION-CALC-1) | fork: `indefinite_calc_percentage::a_calc_padding_of_an_indefinite_basis_keeps_its_length`, `a_calc_padding_of_a_definite_basis_resolves_against_it`, `a_calc_margin_of_an_indefinite_basis_keeps_its_length`; Viper: `viper-layout css_table::tests::calc::a_captions_calc_padding_widens_an_auto_table_by_its_length` | MIT (Viper's own change, from the specification; no browser source read) | candidate; never offered without the owner |
| `aspect-ratio-layout-unit` | a size through an aspect ratio is truncated toward zero to the layout unit, 1/64 px, as an integer division of layout units truncates, once the single-precision error of the ratio is absorbed, so a flex item's ratio size is a layout unit before an embedder rounds the item's size (CSS Sizing 4, `aspect-ratio`; the section below) | none (no register entry existed; Viper issue #1014, L1-ASPECT-RATIO-2) | fork: `aspect_ratio::a_size_through_an_aspect_ratio_is_truncated_to_the_layout_unit`, `a_whole_layout_unit_through_an_inexact_ratio_is_not_cut`; Viper: `viper-layout::aspect_ratio a_flex_columns_ratio_sizes_are_truncated_to_the_layout_unit` | MIT (Viper's own change; the rule follows Chromium's BSD-licensed `length_utils.cc`, no code copied) | candidate; never offered without the owner |
| `aspect-ratio-limits` | a box's minimum and maximum sizes go through its aspect ratio only into an axis whose size is `auto`, never into a definite size (a `min-height` no longer widens a box of definite width), in block layout, its root, a leaf's minimum, an absolutely positioned box, a flex item and a grid item (CSS Sizing 4, aspect-ratio size transfers) | none (no register entry existed; Viper issues #1014, L1-ASPECT-RATIO-2, and #6470, LAYOUT-REPLACED-MINMAX-RATIO-1) | fork: `aspect_ratio::a_minimum_or_maximum_height_does_not_change_a_definite_width`, `aspect_ratio::a_box_of_definite_size_keeps_its_own_limits_positioned_and_as_a_flex_item`; Viper: `viper-layout::aspect_ratio a_minimum_or_maximum_height_does_not_change_a_definite_width`, `viper-layout::replaced_minmax_ratio` | MIT (Viper's own change, from the specification; no browser source read) | candidate; never offered without the owner |
| `aspect-ratio-content-minimum` | where a box's automatic minimum height is content-based (a preferred aspect ratio, `min-height: auto`, neither replaced nor a scroll container), its height through the ratio is a floor for its content's height, in block, leaf and flex row layout; the ratio's height is in the box `box-sizing` names (CSS Sizing 4, automatic content-based minimum sizes) | none (no register entry existed; Viper issue #1014, L1-ASPECT-RATIO-2) | fork: `aspect_ratio::a_ratio_box_grows_to_its_content_unless_its_minimum_is_set_or_it_clips`, `a_content_box_ratio_box_is_sized_through_its_content_box`, `a_flex_items_content_floors_its_ratio_height_from_a_definite_width`; Viper: `viper-layout::aspect_ratio a_ratio_box_grows_to_its_text_in_block_and_flex_layout` | MIT (Viper's own change, from the specification; no browser source read) | candidate; never offered without the owner |
| `grid-first-baseline-own` | a grid container whose first row has no baseline-sharing group takes its first item's own first baseline from the item's final layout, else one synthesized from the item's border box, a scroll container's clamped to its border box (CSS Grid 2, grid container baselines, step 3) | `adr:layout-inline-formatting` (Viper issue #3161, INLINE-GRID-SHRINK-TO-FIT-1) | fork: `tests/viper_patches.rs` `a_grid_takes_its_first_items_own_first_baseline`, `a_grids_first_item_without_a_baseline_or_scrolling_keeps_its_border_box`; Viper: `viper-layout::atomic an_inline_grid_on_the_baseline_shrink_wraps_as_an_atom` | MIT (Viper's own change, from the specification; no browser source read) | candidate; never offered without the owner |
| `flex-replaced-containing-width` | a replaced item of a row whose inner main size is definite is measured, for its flex base size and its automatic minimum, with that size as its containing block's width (`parent_size`), the available spaces unchanged, so a replaced element with a preferred aspect ratio and no natural size can take the stretch fit into the row as its min-content and max-content widths (CSS Sizing 3 §5.1) | none (no register entry existed; Viper issue #3156, TAFFY-FLEX-RATIO-ONLY-BASIS-1) | fork: `tests/viper_patches.rs` `a_replaced_row_item_is_measured_in_the_rows_definite_width`, `only_a_replaced_item_of_a_definite_row_gets_its_width`; Viper: `viper-layout::replaced a_ratio_only_flex_item_fills_a_definite_row` | MIT (Viper's own change, from the specification; no browser source read) | candidate; never offered without the owner |
| `grid-size-rerun-columns` | a grid whose width is measured (`RunMode::ComputeSize` with no known width) goes on to size its rows and its columns again (CSS Grid 2 section 12.1, step 3) when an item crossing an intrinsic column has a preferred aspect ratio and a percentage height, minimum height or maximum height, so the item's width through its ratio from its sized rows reaches the grid's measured width | none (no register entry existed; Viper issue #3158, TAFFY-GRID-PERCENT-HEIGHT-BASIS-1) | fork: `tests/viper_patches.rs` `a_measured_grid_sizes_its_columns_again_after_its_rows`, `a_measured_grid_without_a_row_height_keeps_its_columns`; Viper: `viper-layout::replaced a_measured_grids_ratio_item_takes_its_width_from_its_rows` | MIT (Viper's own change, from the specification; no browser source read) | candidate; never offered without the owner |
| `grid-compressible-inline-only` | a compressible replaced grid item's indefinite percentage preferred or maximum size resolves against zero for its minimum contribution in the inline axis only, not the block axis, as WPT's tentative `css/css-grid/grid-items/replaced-element-016` and `-017` expect; CSS Sizing 3 section 5.2.2 names both axes, and csswg-drafts issue 12133 (open) asks it to match the inline-only reading | none (no register entry existed; Viper issue #3158, TAFFY-GRID-PERCENT-HEIGHT-BASIS-1) | fork: `tests/viper_patches.rs` `a_replaced_grid_items_percentage_height_keeps_its_rows_minimum`, `aspect_ratio::a_replaced_grid_items_percentage_width_keeps_its_columns_minimum_after_the_rows`; Viper: `viper-layout::replaced a_replaced_grid_items_percentage_height_keeps_its_rows_minimum`, `viper-layout::replaced_minmax_ratio`, and the vendored WPT pages above | MIT (Viper's own change, from WPT; no browser source read) | candidate; never offered without the owner; revisit when csswg-drafts issue 12133 is resolved |
| `flex-basis-own-cross-limits` | a definite or stretched cross size that a flex item's base size is measured with is clamped by the item's own cross-axis minimum and maximum only, never by limits transferred from its main-axis minimum and maximum through its aspect ratio; those still bound the cross-axis available space and clamp the hypothetical main size and the automatic minimum; a row sized from its items sums their base sizes within their maximums (CSS Flexbox 1 §9.2 step 3; CSS Sizing 4, aspect-ratio size transfers) | none (no register entry existed; Viper issue #3184, LAYOUT-FLEX-REPLACED-BASIS-UNCLAMPED-1) | fork: `tests/viper_patches.rs` `a_flex_base_size_ignores_a_main_maximum_through_the_ratio`, `a_content_sized_rows_width_takes_its_items_maximums`; Viper: `viper-layout::replaced a_natural_size_flex_items_base_size_ignores_its_maximum` | MIT (Viper's own change, from the specification; no browser source read) | candidate; never offered without the owner |
| `grid-size-rerun-unstretched` | under `grid-size-rerun-columns`, a measured grid's columns sized again (CSS Grid 2 section 12.1, step 3) keep the width the measure was given, indefinite, instead of the first column pass's sum, so 11.8 does not stretch the re-sized `auto` columns back into it | none (no register entry existed; Viper issue #3202, LAYOUT-REPLACED-TRANSFERRED-MAX-1) | fork: `tests/viper_patches.rs` `a_measured_grids_columns_sized_again_do_not_stretch`; Viper: `viper-layout::replaced a_replaced_items_maximum_height_reaches_its_measured_grids_column` | MIT (Viper's own change, from the specification; no browser source read) | candidate; never offered without the owner |
| `grid-transferred-min-not-specified` | a grid item's minimum contribution takes the axis's own specified minimum only, never one transferred through its preferred aspect ratio from the other axis, which is not a specified minimum (CSS Sizing 4 sections 4.2 and 5.1), so the automatic minimum still applies | none (no register entry existed; Viper issue #3202, LAYOUT-REPLACED-TRANSFERRED-MAX-1) | fork: `tests/viper_patches.rs` `a_transferred_minimum_is_not_a_specified_minimum`; Viper: `viper-layout::replaced a_replaced_grid_items_min_width_keeps_its_rows_minimum` | MIT (Viper's own change, from the specification; no browser source read) | candidate; never offered without the owner |
| `block-intrinsic-percent-height` | a block's content-based width measures its children with its definite content height as their containing block's height, so their percentage heights, minimum heights and maximum heights resolve and reach its width through their ratios (CSS 2.1 section 10.5, CSS Sizing 3 section 5.2.1, CSS Sizing 4 section 4.2); an indefinite height stays unresolved | none (no register entry existed; Viper issue #3202, LAYOUT-REPLACED-TRANSFERRED-MAX-1) | fork: `tests/viper_patches.rs` `a_blocks_measured_width_reads_its_childrens_percentage_heights`; Viper: `viper-layout::replaced a_blocks_shrink_to_fit_width_reads_its_replaced_childs_percentage_heights` | MIT (Viper's own change, from the specification; no browser source read) | candidate; never offered without the owner |
| `flex-definite-cross-own-limits` | a flex item's hypothetical cross size, when its own style sets it, is clamped by its own cross-axis minimum and maximum only; limits transferred through its aspect ratio from the main axis clamp an automatic cross size only (CSS Sizing 4 section 4.2) | none (no register entry existed; Viper issue #3202, LAYOUT-REPLACED-TRANSFERRED-MAX-1) | fork: `tests/viper_patches.rs` `a_definite_cross_size_ignores_a_transferred_maximum`; Viper: `viper-layout::replaced a_flex_items_definite_height_ignores_its_maximum_width_through_the_ratio` | MIT (Viper's own change, from the specification; no browser source read) | candidate; never offered without the owner |
| `float-relative-offset` | a relatively positioned float is moved by its offset once the float context has placed its margin box: its output location and its scrollable-overflow contribution take the offset, while the float context, the floats, line boxes and clearance after it keep its unmoved box (CSS 2 §9.4.3); the offset is resolved by the one function an in-flow box's is (`top` over `bottom`; `left` over `right` left to right, `right` over `left` right to left; percentages against the containing block, a vertical one with no definite height `auto`) | none (no register entry existed; Viper issue #6152, LAYOUT-FLOAT-RELATIVE-OFFSET-1) | fork: `tests/viper_patches.rs` `float_relative_offset::a_relative_float_moves_and_what_follows_stays`, `left_wins_in_ltr_right_in_rtl_and_top_over_bottom`, `percentages_resolve_against_the_containing_block`, `the_scrollable_overflow_follows_the_moved_float`; Viper: `viper-layout::float_relative_offset a_relatively_positioned_float_moves_by_its_offsets` | MIT (Viper's own change, from the specification; no browser source read) | candidate; never offered without the owner |
| `stretch-fallback-unsafe` | `align-content: stretch` (and `normal`, which a flex container resolves to it) and a flex container's `justify-content: stretch` fall back to plain `flex-start` when there is one subject or the subjects overflow, so overflowing `wrap-reverse` lines pack from the cross end and overflow toward the cross start, and overflowing `row-reverse` / `column-reverse` items toward the main start; `space-between` keeps its safe `flex-start` and `space-around` / `space-evenly` their safe `center` (CSS Flexbox 1 §8.4, CSS Box Alignment 3 §4.3) | none (no register entry existed; Viper issue #6286, TAFFY-ALIGN-CONTENT-STRETCH-FALLBACK-1) | fork: `tests/viper_patches.rs` `stretch_fallback_unsafe::overflowing_wrap_reverse_lines_overflow_toward_the_cross_start`, `space_between_keeps_its_safe_fallback`, and upstream's xml tests `wrap_reverse_row_align_content_stretch_overflow`, `justify_content_row_reverse_stretch_overflow`, `align_baseline_wrap_reverse_overflow_margin_bottom` and `align_baseline_wrap_reverse_overflow_margin_top` (each in four box-sizing and direction variants); Viper: `viper-layout::align_content_stretch_fallback an_overflowing_stretch_falls_back_to_unsafe_flex_start` | MIT (upstream's change, taken from DioxusLabs/taffy `1009534e10a99b71d1ce3e5ce57e95684c0edb2a`, #1363) | upstream: fixed on `main` by `1009534e10a9` (#1363, 2026-10-25), in no release yet; the patch is dropped at the rebase onto a release that has it |
| `justify-stretch-flex-start` | a flex container's explicit `justify-content: stretch` is resolved to `flex-start`, keeping its safety, beside `normal` (CSS Box Alignment 3 §5.1: in a flex container `stretch` behaves as `flex-start`), so a `row-reverse` or `column-reverse` container packs its items at the main end, where upstream left `stretch` to the alignment offset, which gives `stretch` 0 whatever the direction | none (no register entry existed; Viper issue #6286, TAFFY-ALIGN-CONTENT-STRETCH-FALLBACK-1) | fork: `tests/viper_patches.rs` `justify_stretch_flex_start::a_stretch_justified_reversed_container_packs_at_its_main_end`; Viper: `viper-layout::align_content_stretch_fallback fitting_lines_and_items_match_chrome` | MIT (Viper's own change, from the specification; no browser source read) | Viper's own; report pending (owner, own words) |

### `grid-fr-carry`

`src/compute/grid/track_sizing.rs`, the final loop of `expand_flexible_tracks`.
Blink's `GridTrackSizingAlgorithm::ExpandFlexibleTracks`
(`third_party/blink/renderer/core/layout/grid/grid_track_sizing_algorithm.cc`)
keeps the fr size as a float in raw layout units (1/64 px). For each flexible
set in order, `fr_share = fr_size * flex_factor + leftover`; the expanded size
is `LayoutUnit::FromRawValue(fr_share + FLT_EPSILON)`, a saturating
truncation; when it is at least the set's base size the set takes it and
`leftover = max(fr_share - expanded, 0)`. Taffy's fr size in px times 64 is
exactly Blink's raw fr size (scaling by a power of two commutes with
rounding), so only this loop changes: three 1fr tracks of 1232px are
26,282, 26,283 and 26,282 units (410.65625px, 410.671875px, 410.65625px), as
Chrome sizes them, instead of 410.6667px each. Like Blink's, the carry can
lose the last remainder (seventeen 1fr tracks of 10,879 units are 10,878
units: `FLT_EPSILON` is below the float step at 640 units), and the tracks
never sum to more than the free space.

Limit: Blink sizes adjacent tracks that no item edge separates (such as a
`repeat()` of empty tracks) as one set, divided evenly; Taffy has no sets, so
the carry runs per track.

### `grid-baseline-margin`

`src/compute/grid/alignment.rs`, `align_item_within_area`. Upstream returns a
baseline-aligned item's start margin with the shim that moves the item down
to its row's baseline, so the used margin-top it reports holds the shim (an
item without a margin moved 20px reports 20px). The item still moves by the
shim; the reported margin is its own, as a flex item's is and as Chrome
reports it.

### `flex-aspect-ratio`

`src/compute/flexbox.rs`, two commits.

1. **Upstream commit `eb2c9e1a69e9bf79870758535c2920ccbcee4961`** (Nico
   Burns, "Flexbox: fix automatic minimum size and used cross size for
   aspect-ratio items", read on 2026-10-17 on an upstream work-in-progress
   branch):
   its `src/compute/flexbox.rs` change, unchanged apart from the markers. An
   item whose cross size is transferred from its main size gets its used
   cross size from its flexed main size, and the automatic minimum size is
   clamped by the transferred minimum. Its fixtures and `CHANGELOG.md` are
   not taken: every file this branch changes carries a marker.
2. **Viper's change.** A definite cross size (a stretched one included)
   becomes the flex base size through the ratio in the box that `box-sizing`
   names (CSS Box Sizing 4, `aspect-ratio`; Flexbox 1 §9.2 step 3B): an
   80px-tall `content-box` item with a 1px border and `aspect-ratio: 2` is
   158px wide, not 160px. The hypothetical cross size of an item whose cross
   size is transferred comes from its used main size too (or its content, if
   larger where its automatic minimum size is content-based), so its flex
   line is as tall as the item (Flexbox 1 §9.4 step 7): `flex: 0 0 90px;
   aspect-ratio: 1` with a 1px border was 2px tall in its line's cross size.
   The upstream transfer moves to `transferred_cross_size`, shared by both
   steps. The automatic minimum size in the ratio-dependent axis is the
   item's min-content size when `min-<cross>` is `auto` and the item is not
   a scroll container (CSS Box Sizing 4, `aspect-ratio`): content taller
   than the ratio size then makes both the hypothetical and the used cross
   size larger (upstream's used cross size alone cut such an item to its
   ratio size), and an explicit minimum or a scroll container keeps the
   ratio size.

### `last-baseline`

Two commits. The first adds the keyword (`AlignItemsKeyword::LastBaseline`,
`AlignItems::LAST_BASELINE`, parsed from `last baseline`, `first baseline`
parsed as `baseline`, a serde tag; CSS Box Alignment 3 §4.2) laid out as its
fallback alignment, `safe self-end`, everywhere, with the fork tests, which
fail there. The second lays it out:

- **Containers' last baselines** (`Baselines.last`, which 0.15.0 leaves
  empty for its own algorithms), each rule its specification's first-baseline
  rule with "first" and "last" inverted: a block container's is its last
  in-flow child's that has one (CSS 2.1 §10.8.1, CSS Box Alignment 3 §9.1;
  `src/compute/block.rs`); a flex row's comes from its endmost line, the
  visually last as 0.15.0 takes the visually first for the first baseline:
  the line's last-baseline group's shared baseline, else its first-baseline
  group's, else the last item that has a last baseline, else one synthesized
  from the endmost item's border box; a flex column's from its endmost item
  (the Flexbox 1 Editor's Draft, "Flex Container Baselines"); a grid container's from its last row holding an
  item: the row's last-baseline group (items whose areas end in it), else
  the first-baseline group starting in it, else the last item in grid order
  that has a last baseline, grid order traversed from the end, else one
  synthesized from the last item (the Grid 2 Editor's Draft, "Grid Container
  Baselines"; both drafts read 2026-10-23: the published CR texts lack step
  3, "the item that has a baseline set"). Step 2 of the first
  baselines, a first line's or row's last-baseline group when it has no
  first-baseline group, is added too; without `last baseline` items every
  first baseline is unchanged.
- **Last-baseline sharing groups** (CSS Box Alignment 3 §6.4, §9.2, §9.3):
  in flex, per line (`src/compute/flexbox.rs`), as tall as the largest parts
  above and below the shared baseline; in grid, per row the item's area ends
  in (`src/compute/grid/`), with an end shim beside the first-baseline shim,
  resolved in the same pass, so that the items' distances from their last
  baselines to their margin boxes' bottom edges coincide. The group takes
  its fallback alignment, `safe self-end`, resolved to a physical side
  (§9.3): the bottom of a row, `wrap-reverse` or not; a group taller than
  its line, or an item taller than its area, is start-aligned (the `safe`
  half, §4.4). Items with auto margins
  in the axis, or with a block size that depends on their row, do not
  participate, on the terms of first-baseline items.
- **Groups across a column**: `justify-self: last baseline` in grid (per
  column the item's area ends in) and `align-self: last baseline` in a flex
  column. Horizontal text has no baseline in that axis, so one is
  synthesized from the border box at the line-under edge of the
  axis-compatible writing mode, `vertical-lr` or `vertical-rl`: the left edge
  (§9.1). The group lines those edges up and sits at its self-end: the right
  of a left-to-right container, the left of a right-to-left one. In grid an
  inline shim does it: the group's items are laid out end-aligned once, and
  each one's shim is its distance from the group's edge. These inline shims
  are not part of the columns' track sizing (CSS Grid 2 §12.5 shims both
  axes): a group wider than an `auto` column overflows it; Viper's register
  records it.
- **No group**: absolutely positioned boxes, static positions and
  block-level `justify-self` belong to no shared alignment context and take
  the fallback alignment, `safe self-end` (§4.2); a lone item is end-aligned.

### `size-containment`

Two commits, shared with `scroll-last-baseline`: the first adds the flags,
the keywords and the fork tests, which fail there; the second lays them out.

- **The flags.** `Contain::INLINE_SIZE`, and `Contain::SIZE`, which includes
  it; `contain: strict` is `size layout paint`; `size` and `inline-size`
  exclude each other when parsing (CSS Containment 2 §2).
  `Contain::size_contained_axes` gives the contained axes: both under size
  containment, the inline axis under inline-size containment, which is the
  width in Taffy's horizontal axes.
- **Two phases** (§3.1, "sizing as if empty" and "laying out in-place";
  `src/compute/common/containment.rs`). `compute_block_layout`,
  `compute_flexbox_layout`, `compute_grid_layout` and `compute_leaf_layout`
  first run their own algorithm as a size computation without the box's
  children (a leaf without calling its measure function), in a formatting
  context of the box's own, when a contained axis has no known size. Each
  such axis then takes that size as a known, definite dimension, and the
  algorithm runs again with the children, so they are laid out in the fixed
  size and may overflow it. The box's own properties keep their effect (its
  sizes, minimums, padding, border, aspect ratio and a grid's explicit
  tracks), and so does stretching, which does not depend on content. In
  every intrinsic size the box contributes only that size, so a contained
  item adds nothing of its content to a flex base size, an automatic
  minimum size or a grid track's size (the note of §3.1). A box contained in
  the inline axis only is laid out in its empty width, and its height comes
  from its content as usual (§3.2).
- **Not in the fork:** which boxes containment applies to (§3.1's list:
  boxes without a principal box, tables, internal table and ruby boxes,
  non-atomic inline boxes) is the caller's style; replaced elements' natural
  sizes are the caller's measure function's; `contain-intrinsic-size` is not
  read.

### `scroll-last-baseline`

`CoreStyle::baseline_source` (the CSS `baseline-source` property, a
`Style` field, `auto` by default) and `CoreStyle::is_block_container`
(`Style`: `display: block` or `flow-root`, not a replaced element or a table). CSS Box
Alignment 3 §9.1 gives a block container that is a block-axis scroll
container and whose `baseline-source` is `auto` a last baseline set at its
block-end margin edge, "for legacy reasons". The parent algorithms, which
already clamp a scroll container's baselines to its border box, use that
edge for its last baseline instead (`last_baseline_at_margin_edge`, read
once per item): a block container's last baseline from its last in-flow
child, flex and grid last-baseline sharing groups (the item's last baseline has no
descent below it), and flex and grid containers' last baselines
from their items. First baselines and other boxes are unchanged.
`tests/xml.rs` reads the new field from a `baseline-source` attribute.

### `layout-float-alias`

`pub type LayoutFloat = f32;` in `src/lib.rs`, also in the prelude. Every
`f32` that carries a computed layout number has that type instead: the
`Size`, `Point`, `Rect` and `Line` values of layout inputs, outputs and
results (`Layout`, `LayoutInput`, `LayoutOutput`), `AvailableSpace::Definite`,
known dimensions, intrinsic and content sizes, baselines, track sizes and
offsets, float segments, scrollable overflow, the cache's entries, the
`MaybeMath` and `MaybeResolve` helpers over layout numbers, the context and
results of resolving a length against a basis (`resolve_to_option`,
`resolve_calc_value`), and the `no_std` helpers in `src/util/sys.rs`.

Style values stay `f32`: `CompactLength`'s stored value, the constructors of
`Dimension`, `LengthPercentage`, `LengthPercentageAuto` and the track sizing
functions, `style_helpers`, flex grow and shrink factors and their sums, fr
factors, aspect ratios and `scrollbar_width`. Comments, the bit packing of
the cache keys and the unit tests inside `src/` are unchanged.

The change is mechanical and changes no value: the alias is `f32`. The
whole fork suite passes unchanged, and so do Viper's suites with the new
pin. It is far above the 100-line target of the rules above (about 660
changed lines, each with a marker on its hunk), because it is one type
substitution across the layout code; it makes the later change of the
alias's type one line plus the conversions where style values meet layout
numbers. It is applied with Taffy's own formatting (`cargo fmt`).

### `layout-f64`

`pub type LayoutFloat = f64;` in `src/lib.rs`. With `layout-float-alias`
in place, this is the alias's type plus the places where an `f32` style
value meets a layout number:

- `CompactLength::layout_value()` widens a stored length exactly (every
  `f32` is an `f64`); every length resolve uses it.
- `CompactLength::percent_of(basis)` resolves a percentage as upstream's
  single-precision product of the fraction and the basis, widened
  afterwards. An `f64` product changes rounded results (1% of 50px is
  0.5 in `f32` and 0.49999999 in `f64`, since `0.01f32` is 0.0099999998),
  and 20 of the XML fixture tests fail with it; the single-precision
  product keeps every resolved percentage as it was.
- A size transferred through an aspect ratio (`maybe_apply_aspect_ratio`,
  the leaf's height, a flex item's ratio-derived flex basis and main size)
  is upstream's single-precision product or quotient, widened
  (`geometry::ratio_mul`, `ratio_div`): 70px through 50 / 35 is 100px in
  `f32`, and the `f64` product of the `f32` ratio is 100.0000024px, which
  a box's offset then truncates one unit short (a Viper corpus case shows
  it).
- Flex grow and shrink factors, fr factors and `scrollbar_width` widen
  where they meet layout numbers; a `FlexItem`'s factors are layout
  numbers.
- `grid-fr-carry`'s loop keeps its fr size, shares and remainders in `f32`
  with `f32::EPSILON`, as that patch defines them; only the expanded size, a
  whole number of layout units, widens. So percentages, fr shares and
  sizes through an aspect ratio are exact only as far as `f32` reaches: above 2^18 px a result may be off by
  half an `f32` step (1/64 px just above 2^18 px, up to 1 px near 2^25 px;
  `width: 100%` of a 300,000.015625px container is 300,000px), as upstream's
  are. Sums, positions and every other layout number are exact.
- `AvailableSpace::is_roughly_equal` compares within `LayoutFloat::EPSILON`
  (`layout-float-alias`'s line), now `f64`'s; nothing in Taffy or Viper
  calls it.
- The cache keys pack two `f64`s in a `u128` (`DimBits = u64`,
  `KeyBits = u128`), as upstream packs two `f32`s in a `u64`; any narrower
  packing would let two sizes share a key.
- Casts that became same-type casts are removed (`float.rs`, the line
  balancing in `flexbox.rs`, whose `to_size` clamp stays at `f32::MAX`);
  `Size<Dimension>::from_lengths` and `from_percent` take `f32` again, as
  the base's style constructors do.

Tests, examples and the `cfg(test)` modules take the alias's type. The
whole fork suite passes unchanged apart from the two alias proofs of
`layout-float-alias`, which now assert `f64` and an exact sum. About 280
added and 150 removed lines under `src/` (markers and comments included),
above the 100-line target, because each meeting point of a style value
and a layout number is its own hunk with its own marker.

### `subgrid-placement`

CSS Grid 2 section 9, its first part (V13b-2f3a); `subgrid-sizing`
(V13b-2f3b) adds the subgrid's items to the parent's track sizing.

- **The style.** `GridContainerStyle::grid_template_subgrid(axis)`, `false`
  by default, forwarded by the `&T` implementation; `Style` answers from its
  field `grid_template_subgrid` (`x` the columns, `y` the rows). In a
  subgridded axis the track template is ignored and the existing line-name
  methods give the subgrid's own `<line-name-list>`, one set per line with
  repetitions expanded.
- **The channel** (`src/tree/traits.rs`). Taffy has no input from a parent's
  layout to a child's but the tree: `LayoutInput` is a cache key, and a child
  is laid out through the host's `compute_child_layout`. So
  `LayoutGridContainer` gains `set_subgrid_tracks` and `subgrid_tracks`,
  optional like `set_detailed_grid_info` (a no-op and `None`). A parent grid
  stores a `SubgridTracks` (`src/compute/grid/subgrid.rs`, exported) for a
  subgrid item just before the item's final layout and takes it back just
  after; a host that caches layouts drops the item's cache when the value
  changes. So the take-back drops the entry of the final layout just
  computed, and each final layout of a subgrid reruns its own grid pass; its
  children stay cached, so the cost is bounded. In an axis it does not
  subgrid, the item's intrinsic sizes during the parent's track sizing are
  measured without it, as an ordinary grid's.
- **What the parent gives** (per subgridded axis): the used sizes of the
  spanned tracks and of the gutters between them, alternating; a gutter is the
  space between its tracks' used positions, so content distribution's space
  is in it. And the names of the `n + 1` lines: the parent's named lines
  (its own subgrid names included, so nesting works level by level) and the
  `<area>-start` and `<area>-end` names of its areas' edges. A subgrid whose
  inline direction runs against its parent's takes the columns and their
  names in reverse.
- **The subgrid's grid** (`compute_grid_layout`, when the tree holds tracks
  for the node). In a subgridded axis: the explicit track count is the span,
  with no repetition and whatever its own areas; its lines take the parent's
  names beside its own; its items are placed as usual (hypothetical implicit
  lines resolve their placement) and then clamped into the span as an
  overlarge grid clamps them, since the axis has no implicit tracks; its
  tracks are fixed at exactly the given sizes (`GridTrack::exact`, which track
  sizing keeps), its first track less its margin, border and padding at its
  start and its last less those at its end, never below zero (and with a
  gap of its own, `subgrid-sizing`), so its lines
  fall on the parent's and its edge items keep clear of those edges. The
  parent lays the subgrid out stretched in that axis, its `align-self` or
  `justify-self` and its sizes there ignored, and no aspect ratio transfers a
  size into it.
- **Not yet:** baseline sharing across the subgrid; `repeat(auto-fill, ...)`
  in a `<line-name-list>` is the caller's to expand; an orthogonal subgrid is
  the caller's to give transposed tracks; `TaffyTree` does not store subgrid
  tracks yet.
- **Size.** About 250 changed code lines (the ledger's target is 100):
  the task's plan allows the fork 500.

### `subgrid-sizing`

CSS Grid 2 section 9, its second part (V13b-2f3b): a subgrid's items size
its parent's tracks.

- **The subgrid is empty for sizing** in its subgridded axes: the parent's
  track sizing skips it there (`GridItem::sizes_tracks`), and sizes it as
  any item in an axis it does not subgrid.
- **Its items take its place.** After placement and before track sizing,
  the parent runs each subgrid item's grid pass in a collecting mode
  (`grid_layout`'s `collect`): the subgrid places its items in stand-in
  tracks of the span (the parent's line names and gap, zero sizes), collects
  its own subgrid items' items the same way, and hands them all back without
  laying anything out. The parent moves them into its own lines (in reverse
  when the subgrid's columns run against its own; in an axis the subgrid
  does not subgrid, onto its area there, where they size nothing) and sizes
  its tracks with them as with its own items, until track alignment, where
  it drops them. Only items that size some axis are kept.
- **Extra margins** (`GridItem::subgrid_margin`, added to the item's margins
  wherever track sizing reads them): at the subgrid's edge lines its margin,
  border and padding there (in its own order of the axis), at its other
  lines half its gap's difference from the parent's; in an axis it does not
  subgrid, all of them. Its scrollbar gutter counts with its padding.
  Through nested subgrids they add up level by level.
- **Baselines.** Only items that size the parent's rows share its rows'
  baselines (`resolve_baseline_group_shims`): the items of a subgrid of its
  columns keep theirs to its own rows.
- **Gaps.** `GridContainerStyle::gap_normal`, `false` in both axes by
  default, says whether a container's gap is `normal`; a `normal` gap in a
  subgridded axis is the parent's (its gap value, `SubgridAxis::gap`, without
  content distribution's space). With a gap of its own a subgrid's gutters
  are the parent's less the difference, and its tracks beside each gutter
  take half of it, so its gutters stay centred on the parent's. `Style`
  answers from its `gap_normal` field, `false` in both axes by default.
- **Not yet:** a subgrid's item measured in the parent's sizing resolves its
  percentages against the parent's content box, not the subgrid's, and so do
  the subgrid's own percentage margin, border and padding read in the
  collecting mode for the extra margins. The items of a subgrid of its rows
  join the parent's row baseline groups in sizing, but the subgrid's own
  layout does not align them with the parent's items. The items of a
  subgrid of one axis are measured in its own tracks of the other through
  `subgrid-own-tracks`, with its "not yet" cases. The rest of section 9's
  "not yet" list under `subgrid-placement`.
- **Size.** About 300 changed code lines; the task's plan allows the fork
  500.

### `subgrid-own-tracks`

CSS Grid 2 section 12.1 for a subgrid of one axis (V13b-2f3c): its items
are measured in its own tracks of the other axis, which it sizes once the
parent has sized its tracks there. Before this patch they were measured
across its whole area there, so a subgrid that was not stretched or had
more than one track of its own sized the parent's tracks as an ordinary
item. That fallback stays only for the nested shapes listed under "Not yet".

- **Its own rows first.** Before the parent sizes its columns, each
  subgrid item that subgrids only its columns sizes its own rows in the
  parent's row estimate (section 12.1, step 1: a span of the parent's rows
  is the sum of their definite maximums, and indefinite if one has none;
  `OwnTracks::estimate`), so its items' contributions to the columns are
  measured in their own rows, not in the parent's row.
- **Its own tracks.** After the parent sizes its columns, and again after
  its rows and after the section 12.1 column re-run (`size_own_tracks`),
  each subgrid item that subgrids only the other axis gets its box in the
  axis just sized (its area, less its margins, through its own size
  properties) and runs its grid pass in the collecting mode with
  `Collect::own` set to that axis: it sizes its own tracks of that axis with
  its items (its subgridded axis's stand-ins are `auto` while the parent has
  not sized it, the parent's sizes once it has, `Collect::sized`), and its
  nested subgrids do the same level by level.
- **Each item's own area** (`GridItem::own_area`) is the span of its own
  tracks there; `grid_area_size` answers it in that axis, so the item's
  known size, available space and percentage basis there are its own area,
  and its contributions to the parent's tracks of the other axis follow.
  No extra margin is added in that axis: the area is inside the subgrid's
  insets.
- **The parent** finds a subgrid's items among its own by their position
  (`SubgridItem::collected`) and clears their area caches. If a pass finds
  a different number of items than the collection did, that subgrid sizes
  the parent's tracks as an ordinary item from then on.
- **Why the column re-run did not cover a missing first step.** Without the
  pre-pass, a column subgrid in a parent row of definite size measured its
  items in that row; the grid's width was then fixed from that first column
  sum, and the section 12.1 re-run stretched the `auto` column to it, so
  the re-run's check could not shrink it back.
- **Values changed from `subgrid-sizing`** (both closer to section 9): a
  row subgrid with `aspect-ratio: 4` and one `auto` parent column now sizes
  the row from its item's 200px, not from its own ratio (50 before, the
  item overflowing); a right-to-left column subgrid with own rows `50px
  100px` over two `auto` columns gives them 50 and 100, not 75 and 75.
- **Not yet:** a subgrid of one axis inside a subgrid of both, and a subgrid
  of one axis whose own axis is subgridded by the subgrid of one axis it
  is in, keep `subgrid-sizing`'s earlier fallback (`Collect::fallback`):
  measured across their area in the other axis when they fill it and have
  at most one own track there that fills it, otherwise sized as an
  ordinary item (`Collect::ordinary`).
- **Cost.** Each level of nested one-axis subgrids adds a collecting pass
  per own-track pass, so time grows polynomially with depth; a chain of
  row subgrids with own columns `1fr 1fr` took 1, 5 and 11 ms at depths
  4, 8 and 12 in a debug test build on one 4-CPU server (2, 5 and 7 ms
  with `subgrid-sizing` alone).
- **Size.** About 350 changed lines in `src` (303 added, 46 removed); the
  card allows 500.

### `float-beside-earlier-float`

A float placed beside an earlier, shorter float, such as one that hangs out
of a preceding block, and reaching below the float context's last segment
(issue #1128 of Viper, TAFFY-FLOAT-SEGMENTS). `place_floated_box_inner`
recorded such a float only in the existing segments: when no end segment
was found, it pushed a gap segment up to `min_y`, which is never past the
last segment there, since the start segment ends after `min_y`. So the
float was recorded only down to the shorter float's bottom, and below it
`has_active_floats` answered false: `find_bfc_slot` returned before it
applied clearance, so a cleared box establishing a formatting context
(a table, a flow root) was placed as if no float were there, and lines,
later floats and such boxes there took the whole width.

- **The segment.** The patch pushes a segment from the last segment's end
  to the float's bottom; the loop that follows sets the float's side on it
  as on the others. The other side's inset is 0 and `has_float` false: no
  float is there.
- **From the owner's fix.** The change is commit `169e636d` of
  `fix-float-tail-below-earlier-floats` (upstream PR #1212, issue #1211),
  with one difference: that commit gave the new segment the containing
  block's insets on both sides, as upstream's segment for a float placed
  below all others does, so a box in a containing block with smaller
  insets was narrowed on the side without a float
  (`the_part_below_has_no_inset_on_the_other_side`). The branch's
  generated fixtures and its changelog line are not taken.
- **Measured.** TF-FLOAT (2026-10-18) measured the owner's fix and did
  not adopt it: its only loss, 8 values of `float-20-overflowing-parent`
  at 800px, came from layout above the float that Viper did not do yet
  (lines beside floats, the cleared generated box at the end of the
  float's parent). Both exist since, and on Viper's corpus the patch now
  gains 50 values against Chrome's goldens and loses none. Viper's ADR
  0028 records both measurements.


### `shrink-to-fit-percentages`

A float with `width: auto`, whose width comes from its content, laid out
its children with their percentages unresolved (Viper issue #981, L1-FLOATS-2; the layout
corpus's `float-15-shrink-to-fit-widths`). `compute_inner` generates the
item list once, against the box's known width, which is none here: a
`width: 50%` child counts as `auto`, as it must for the box's intrinsic
width (CSS Sizing 3 §5.2.1), but then stays `auto` in the final layout and
stretches to the whole box. Chrome resolves it against the box's width once
that is known.

- **The patch.** After the box's width is found from its content,
  `compute_inner` generates the item list again against that width, less
  the box's padding, border and scrollbar gutter, the basis that
  `perform_final_layout_on_in_flow_children` uses. The children's
  percentage widths and paddings then resolve; the intrinsic width they
  contributed to is unchanged. A box whose width is known already (`width`
  set, stretched by its parent, or an absolutely positioned box, which
  Taffy lays out at its measured width) is not affected; a percentage
  maximum already resolved there, in the child's own layout.
- **Tests.** Both fork tests fail without the patch: the `width: 50%`
  child is 100px, and the 10% padding is left out of the content-box
  child's border box.
- **Upstream.** Upstream `main` has the same code. The upstream work in
  progress `a9d478ca` (below) would size a float's fit-content width before
  its layout as a known width, which fixes this too, but it measures each
  float twice and is aimed at floated flex and grid containers; it is not
  taken.

### `indefinite-calc-percentage`

A `calc()` padding, border, margin or gap whose percentage basis is
indefinite lost its lengths too (Viper issue #983, L1-CAPTION-CALC-1; the
layout corpus's `table-29-caption-calc-sides`). `ResolveOrZero` for
`LengthPercentage` and `LengthPercentageAuto` returns 0 when
`maybe_resolve` has no basis, and `maybe_resolve` gives none for a `calc()`
then, so `padding-right: calc(2% + 6px)` added nothing to a box's
min-content contribution. CSS Sizing 3 §5.2.1 resolves such a cyclic
percentage against zero for the contribution, as `resolve_or_zero` already
does for a lone percentage; Chrome evaluates the `calc()` against a basis
of 0 and keeps the 6px.

- **The patch.** With no basis, `resolve_or_zero` evaluates a plain
  `calc()` through the tree's calc resolver against a basis of 0
  (`calc_of_zero` in `src/util/resolve.rs`). A value with a basis, a
  length, a lone percentage and `auto` resolve as before; `maybe_resolve`,
  and so a `calc()` size (`Dimension`), are unchanged, since an indefinite
  percentage size behaves as `auto`, not as 0.
- **Tests.** The indefinite padding and margin tests fail without the
  patch (the leaf is 50px, not 56px; the margin is 0, not 6px); the
  definite test passes both ways.
- **Upstream.** Upstream `main` has the same code.

### `aspect-ratio-layout-unit`

`src/geometry.rs`, `ratio_mul` and `ratio_div`, through which every size
goes through an aspect ratio. Blink transfers a size through a ratio with
`LayoutUnit::MulDiv` (`BlockSizeFromAspectRatio` and
`InlineSizeFromAspectRatio` in
`third_party/blink/renderer/core/layout/length_utils.cc`), an integer
division of layout units that truncates; Taffy kept the exact quotient.
An embedder that truncates every size to its unit sees no difference, but
one that rounds a flex item's size to the nearest unit, as Viper does for
flexed sizes, made a flex column's 503.59375px-wide `aspect-ratio: 4` item
125.90625px high where Chrome's is 125.890625px (Viper issue #1014; the
corpus design `flex-20-aspect-ratio-items`). The product or quotient stays
single-precision (`layout-f64`), then is truncated toward zero to 1/64 px,
the unit `grid-fr-carry` uses. The ratio is one `f32`, where Blink keeps its
two integers, so a size that is exactly a whole unit can land a few `f32`
steps below it (70px at `16 / 7` is 30.624998px): within four steps of the
next unit (`RATIO_SLACK`), the size is that unit (30.625px, Chrome's), not
one unit less. An embedder that already truncated every size gains that
too: its sizes through such a ratio were 1/64 px short before this patch.

### `aspect-ratio-limits`

`src/compute/common/aspect_ratio.rs` (`transfer_limits`), used by
`src/compute/block.rs` (the box's own limits and its children's),
`src/compute/mod.rs` (a block root), `src/compute/leaf.rs` (its
minimum), `src/compute/oof.rs` (an absolutely positioned box,
`layout_oof_box`), `src/compute/flexbox.rs` (an item's limits,
`FlexItem::limits`, for its hypothetical main size, its maximum main size
and its definite cross size while the container is sized) and
`src/compute/grid/types/grid_item.rs` with `src/compute/grid/alignment.rs`
(a grid item's known dimensions and its final size). Upstream filled a missing minimum or maximum in either axis from
the other through the ratio, whatever the box's sizes, so
`width: 200px; aspect-ratio: 4; min-height: 80px` was 320px wide and
`width: 30%; aspect-ratio: 1; max-height: 90px` 90px wide; Chrome keeps the
200px and the 30% (the corpus design `block-15-aspect-ratio`). A limit now
goes into an axis only when the box's size there is `auto`: with both
sizes `auto` it still goes either way, as Chrome narrows a stretched
`max-height: 20px; aspect-ratio: 2` block to 40px (upstream's fixture
`block_aspect_ratio_fill_max_width`).

Since LAYOUT-REPLACED-MINMAX-RATIO-1 (Viper issue #6470) the rule also
holds for an absolutely positioned box, a flex item and a grid item. A
positioned `width: 100%; height: 100%; max-width: 100%` image in a box
140px wide and 248.875px high was 140 × 78.75 once its 16:9 natural ratio
arrived (its maximum width through the ratio capped its height), and a
`width: 70px; height: 50px; min-height: 120px` image item was widened to
213.33px in a row; Chrome 158 keeps 140 × 248.875 and 70 × 120 (step 0's 44
cases, https://github.com/Zeus-Development/viper/issues/6470#issuecomment-7910536473).
With an `auto` size the limits still go through the ratio, so a positioned
box whose width comes from its insets is narrowed by its `max-height`
(WPT's `css-sizing/aspect-ratio/abspos-021`). A grid item keeps
`subgrid-placement`'s rule: no transfer into a subgridded axis.

Limit: a flex or grid container's own limits (`src/compute/flexbox.rs`,
`src/compute/grid/mod.rs`) still go either way, as upstream sends them.
The content size suggestion of a flex item's automatic minimum keeps the
transferred limits, as CSS Flexbox 1 section 4.5 asks.

### `aspect-ratio-content-minimum`

`src/compute/common/aspect_ratio.rs`, used by `src/compute/block.rs`,
`src/compute/mod.rs`, `src/compute/leaf.rs` and `src/compute/flexbox.rs`. A box with a preferred
aspect ratio that is neither replaced nor a scroll container and has
`min-height: auto` has a content-based automatic minimum height. Upstream
took the height through the ratio as the box's size, so a 150px-wide
`aspect-ratio: 3` box was 50px high whatever its content; Chrome grows it
to its text (`block-15-aspect-ratio`'s `#t`, 154px).

- **Block and leaf.** The parent, or the root, leaves such a height
  unknown (`size_through_ratio`), and the box takes the larger of the
  ratio's height and its content's: `compute_inner` keeps the ratio's height
  as a floor, still the children's percentage basis, and the leaf's measure
  no longer receives it. The content is capped by the box's own maximum
  height only, not by one transferred from `max-width`: Chrome makes a
  stretched `max-width: 40px; aspect-ratio: 2` box with 60px of text 60px
  high (upstream's fixture `block_aspect_ratio_fill_max_height`).
- **The ratio's height** is computed in the box that `box-sizing` names
  (`ratio_height`, `known_through_ratio`). Upstream divided the border box,
  which a `content-box` box with padding reached once its parent stopped
  passing the height: 210px wide with 15px of padding and border a side and
  `aspect-ratio: 3 / 2` gave 140px, not 150px.
- **Flex rows.** An item whose cross size goes through its ratio from a
  definite main size (`width: 150px`) is measured too, as `flex-aspect-ratio`
  measures one whose main size is its flex basis, so its content floors its
  hypothetical and used cross sizes (`flex-20-aspect-ratio-items`'s `#txt`,
  54px where the ratio gives 50px). A column, whose cross axis is the
  inline axis, keeps the ratio's width.
- **Limits.** The inline-axis content-based minimum (a box whose height
  determines its width) is not applied.

### `grid-first-baseline-own`

`src/compute/grid/mod.rs`. A grid container's first baseline comes from
its first row (CSS Grid 2, grid container baselines). With no item there
in a baseline-sharing group, step 3 takes the first item's own first
baseline, and synthesizes one from its border box only when it has none.
Upstream took that item's bottom edge whether it had a baseline or not
(`item.baseline` is set only for baseline-aligned items), so a grid
holding a line of text had its baseline at the line's bottom, 22px down
instead of 17px, and every box aligned with it moved.

- **The patch.** Without a baseline-sharing group (and without
  `last-baseline`'s last-baseline group), the container's first baseline
  is the first item's top plus its own first baseline from its final
  layout (`final_baselines.first`, which `last-baseline` keeps), clamped to
  its border box when it is a scroll container, as a baseline-aligned
  item's is; an item without one keeps the bottom edge
  (`own_first_baseline`). A baseline-sharing group is unchanged.
- **Where it shows.** Any grid container aligned by its first baseline:
  an inline grid on its line's baseline (which Viper laid out as a block
  until this patch, Viper issue #3161), a grid as a baseline-aligned flex
  or grid item, a grid in a table cell on its row's baseline.
- **Tests.** `a_grid_takes_its_first_items_own_first_baseline` fails
  without the patch (the line beside the grid is 24px down, not 0);
  `a_grids_first_item_without_a_baseline_or_scrolling_keeps_its_border_box`
  passes both ways.
- **Upstream.** Upstream `main` has the same code.

### `flex-replaced-containing-width`

`src/compute/flexbox.rs`, `determine_flex_base_size`. A replaced element
with a preferred aspect ratio and no natural size (an SVG image with only
a `viewBox`, a box with `aspect-ratio` alone) has no width of its own: its
min-content and max-content widths are the stretch fit into its
containing block when that block's width is definite, and nothing when the
block's width depends on the element (CSS Sizing 3 §5.1). Upstream
measures a flex item's base size and its automatic minimum with no
main-axis containing block, so a leaf can't tell a 300px row (where such
an image is 300 wide) from an `inline-flex` being sized (where it is 0
wide).

- **The patch.** In a row whose inner main size is definite
  (`known_main_size_is_definite`), a replaced item (`CoreStyle::is_replaced`)
  is measured for its flex base size (step E) and its automatic minimum with
  that size as the width of its `parent_size`. The available spaces stay
  max-content and min-content, so a leaf's rules under those constraints
  (a compressible replaced element's zero min-content width) are kept. Columns,
  rows sized from their content and non-replaced items are unchanged.
- **Where it shows.** A ratio-only image in a flex row of definite width,
  which the embedder's leaf now stretch-fits; the item's own percentage
  padding, margins and limits resolve against the row's width in these
  measures, as in its final layout.
- **Tests.** `a_replaced_row_item_is_measured_in_the_rows_definite_width`
  fails without the patch (the leaf is 0 × 0, then 200 × 400 beside an item
  that does not shrink); `only_a_replaced_item_of_a_definite_row_gets_its_width`
  passes both ways.
- **Upstream.** Upstream `main` has the same code.

### `grid-size-rerun-columns`

`src/compute/grid/mod.rs`, `grid_layout`, and `src/compute/grid/types/grid_item.rs`. CSS Grid 2 section 12.1
sizes a grid's columns, then its rows, then (step 3) its columns once more when an item's min-content contribution
changed with the rows' sizes. Upstream runs step 3 only while laying the grid out: a size measure returns after the
first column pass (only the width asked) or after the rows. So a grid whose width is measured, as a flex item's base
size, a float's or an inline grid's shrink-to-fit width, keeps its first columns. An image with only a `viewBox` and
`height: 100%` in a 26px grid with one `auto` row adds no width in the first pass (its row has no size yet), and
once the row has stretched to 26px its width through its ratio is 100.14px (104:27), which the measured grid lost.

- **The patch.** A measure with no known width whose items include one that can read its rows
  (`GridItem::inline_contribution_reads_rows`: it crosses an intrinsic column, has a preferred aspect ratio, and its
  height, minimum height or maximum height is a percentage) skips both early returns, so it sizes the rows, runs
  upstream's own step-3 check and column rerun, and returns the grid's size after them. Every other measure keeps
  the early returns, so no other grid sizes its rows for a width.
- **The cache.** The measured size stays a function of the measure's inputs alone, so its cache entries hold.
- **Tests.** `a_measured_grid_sizes_its_columns_again_after_its_rows` fails without the patch (the grid is 0 wide);
  `a_measured_grid_without_a_row_height_keeps_its_columns` passes both ways.
- **Upstream.** Upstream `main` has the same code.

### `grid-compressible-inline-only`

`src/compute/grid/types/grid_item.rs`, `GridItem::minimum_contribution`. CSS Sizing 3 section 5.2.2 resolves a
compressible replaced element's cyclic percentage preferred or maximum size against zero for its min-content
contribution, in both axes. Taffy's `CoreStyle::is_compressible_replaced` counts every replaced element, so in a
grid's block axis an image at `height: 100%` in an intrinsic row had a content-based minimum of 0: a 300px grid,
26px high, with one `auto` row and an image filling its column (77.88px high through its ratio) stretched the row to
26px and the image to 100.14 × 26. WPT's tentative `css/css-grid/grid-items/replaced-element-016` and `-017`
expect the block-axis contribution uncompressed (a canvas at `block-size: 100%` or `max-block-size: 50%` in a
`min-content` row), and csswg-drafts issue 12133, open, asks the specification to read the same.

- **The patch.** The zero resolution applies in the inline axis only, both for a definite preferred size clamped by
  a percentage maximum and for the content-based minimum's cap. The inline axis is unchanged.
- **Tests.** `a_replaced_grid_items_percentage_height_keeps_its_rows_minimum` fails without the patch (the image is
  100.14 × 26, not 300 × 77.88). Viper vendors the two WPT pages.
- **Revisit** when csswg-drafts issue 12133 is resolved: a resolution for both axes retires this patch.
- **Upstream.** Upstream `main` has the same code.

Since LAYOUT-REPLACED-MINMAX-RATIO-1 (Viper issue #6470), `GridItem::minimum_contribution` also resolves such an
item's percentage width against zero when it takes the item's preferred size, in the inline axis only, instead of
taking its height through the ratio. Once the rows are sized, CSS Grid 2 section 12.1's step 3 sizes the columns
again, and a `width: 100%; height: 100%` image then had a definite height: alone in a 140px grid with one `auto`
column, its 16:9 image made the column 442.44px (Chrome 158: 140px). The first column pass, with no row sizes,
already gave zero. Fork test: `aspect_ratio::a_replaced_grid_items_percentage_width_keeps_its_columns_minimum_after_the_rows`.

### `flex-basis-own-cross-limits`

`src/compute/flexbox.rs`, `determine_flex_base_size`. The flex base size
ignores the item's main-axis minimum and maximum; only the hypothetical
main size is clamped by them (CSS Flexbox 1 §9.2 step 3,
https://drafts.csswg.org/css-flexbox-1/#algo-main-item). Upstream clamps
the definite cross size of the base-size measure, and the stretched cross
size it takes from the cross-axis available space, by the item's minimum
and maximum *transferred* through its aspect ratio
(`maybe_apply_aspect_ratio`, csswg-drafts issue 10997). For an item whose
cross size is `auto`, that transfer turns its main-axis limits into
cross-axis ones: a stretched 500 × 50 image with `max-width: 150px` in a
row of indefinite height is measured 15 high, so its base size through its
ratio is 150. Beside a 250px item in a 300px row it then shrinks from 150,
to 112.5 (and the other item to 187.5), where Chrome 158 shrinks it from
500 to its maximum and gives 150 and 150.

- **The patch.** The item's definite cross size, and its stretched cross
  size, are clamped by its own cross-axis minimum and maximum only. The
  cross-axis available space keeps upstream's transferred limits: there
  they size the item's content (a column item with `max-height: 20px` and
  `aspect-ratio: 2` wraps its text within 40px, upstream's
  `aspect_ratio_flex_column_fill_max_width` fixtures, Chrome's 40 × 20),
  and they still clamp the hypothetical main size and the content size
  suggestion of the automatic minimum.
- **The container's width from its items.** A row whose width comes from
  its items under a definite available width (a float's flex box, an
  `inline-flex` being sized; `determine_container_main_size`) summed their
  flex base sizes floored by their minimums but not capped by their
  maximums. Upstream's clamped base size hid that for these items; with the
  base size of 500 the float's row above was 750 wide. The sum now takes
  each base size within the item's maximum (its own, or one transferred
  from its cross-axis maximum: `max_main_size`), as its hypothetical main
  size does, so the row is 400 wide, as in Chrome 158. This also caps a
  non-replaced item's base size by its maximum there.
- **Where it shows.** A replaced or `aspect-ratio` item with a main-axis
  maximum or minimum, stretched or with a definite cross size, that flexes
  against other items: `img { max-width: 100% }` in a navigation row.
- **Tests.** `a_flex_base_size_ignores_a_main_maximum_through_the_ratio`
  fails without the patch (112.5 and 187.5; 225 and 75);
  `a_content_sized_rows_width_takes_its_items_maximums` checks the row's
  width (400 beside a 250px item, Viper's float case f1; 200 beside a 50px
  item, its `inline-flex` case i1; 750 and 550 with the base-size change
  alone); the upstream fixture suite passes with it, unchanged.
- **Upstream.** Upstream `main` has the same code.

### `grid-size-rerun-unstretched`

`src/compute/grid/mod.rs`, `grid_layout`. `grid-size-rerun-columns` lets a
grid whose width is measured size its columns again once its rows are
sized (CSS Grid 2 section 12.1, step 3). Before the rows are sized, upstream
sets the grid's inner width to the first column pass's sum, and before the
rerun to the container's content box from that sum. In a measure that width
is not the container's: it is what the measure is finding. So the columns
sized again had a definite width to stretch their `auto` tracks into (11.8,
"Stretch auto Tracks"), the first pass's own. A canvas at `max-height: 50%`,
100 × 100, alone in an `auto` grid in a flex row: the row is its natural
100px, its maximum then 50px, its width through its ratio 50px, and the
column sized again was 50px plus the 50px left of the first pass's 100px,
100px, where CSS Grid's sizing under a max-content constraint and Chrome 158
give 50px.

- **The patch.** Under `grid-size-rerun-columns`'s re-run only (a measure
  with no known width), the columns sized again keep the inner width the
  measure was given (none). The rows keep their sized height, which the
  items' percentages read. Every layout with a width is unchanged, and so
  is a grid with a percentage column, which upstream resolves against that
  width when the columns are sized again.
- **Tests.** `a_measured_grids_columns_sized_again_do_not_stretch` fails
  without the patch (the grid is 100 wide).
- **Upstream.** Upstream `main` has the same code; `grid-size-rerun-columns`
  is the fork's own.

### `grid-transferred-min-not-specified`

`src/compute/grid/types/grid_item.rs`, `GridItem::minimum_contribution`.
When an item's preferred size behaves as `auto`, its minimum contribution is
its specified minimum when it has one, else its automatic minimum. Upstream
read the minimum after `maybe_apply_aspect_ratio`, so a minimum of the other
axis, transferred through the item's preferred aspect ratio, counted as this
axis's specified minimum. CSS Sizing 4 sections 4.2 and 5.1 transfer a
minimum into the other axis as a limit of the automatic size, not as a
specified minimum, so the automatic minimum still applies. A canvas at
`min-width: 0; max-height: 50%` in a 26px grid: its `min-width: 0` became a
minimum height of 0, its row's minimum 0, the row stretched to 26px and the
canvas was 13 × 13, where the content-based minimum keeps the row at its
natural 100px and the canvas at 50 × 50 (Chrome 158).

- **The patch.** The specified-minimum fallback reads the axis's own
  minimum only, plus the box-sizing adjustment as before.
- **Tests.** `a_transferred_minimum_is_not_a_specified_minimum` fails
  without the patch (13 × 13).
- **Upstream.** Upstream `main` has the same code.

### `block-intrinsic-percent-height`

`src/compute/block.rs`, `determine_content_based_container_width`. A
block's content-based width measures each in-flow child. Upstream gave the
measure no parent size, so a child's percentage height, minimum height or
maximum height never resolved there, even when the block's height is
definite (CSS 2.1 section 10.5, CSS Sizing 3 section 5.2.1), and a replaced
child's width through its ratio (CSS Sizing 4 section 4.2) used its natural
size. An image at `max-height: 50%` in an 80px block in a float was laid out
40 × 40, but the float was its natural 100px wide, where CSS and Chrome 158
give 40px.

- **The patch.** The measure's parent size is the block's content height
  when it is definite, the percentage basis the block's layout already
  uses, and no width. An indefinite height (the cyclic case) stays
  unresolved, as upstream.
- **The cache.** A measure's cache key holds the parent's width, not its
  height. The child's final layout reads the same height as this measure
  (the block's own percentage basis), so the two agree; a block whose
  definite height changes between measures of one pass would read an entry
  of the other height, as upstream already does for its children's
  percentage heights.
- **Tests.** `a_blocks_measured_width_reads_its_childrens_percentage_heights`
  fails without the patch (100 wide); its block without a height passes
  both ways.
- **Upstream.** Upstream `main` has the same code.

### `flex-definite-cross-own-limits`

`src/compute/flexbox.rs`, `determine_hypothetical_cross_size`. CSS Sizing 4
section 4.2 transfers an item's minimum and maximum through its preferred
aspect ratio into the other axis as limits of an automatic size there. Taffy
clamped every hypothetical cross size by the transferred limits, a definite
one too: a 500 × 50 image at `height: 50px; max-width: 150px` in a flex row
took its maximum width through its ratio, 15, as a maximum height, and was
150 × 15, where its height is the 50px it sets and Chrome 158 gives
150 × 50.

- **The patch.** A cross size the item's own style sets (not `auto`) is
  clamped by the item's own cross-axis minimum and maximum; an automatic
  cross size, transferred from a definite main size, keeps the transferred
  limits, as upstream.
- **Tests.** `a_definite_cross_size_ignores_a_transferred_maximum` fails
  without the patch (150 × 15); its `height: auto` case is 150 × 15 both
  ways.
- **Upstream.** Upstream `main` has the same code.

### `float-relative-offset`

`src/compute/block.rs`, `perform_final_layout_on_in_flow_children` and the
new `relative_offset`. CSS 2 §9.4.3 moves a relatively positioned box by its
offset after it is laid out, floats included, without moving any other box:
the floats and line boxes after it are placed as if it had not moved. Taffy
resolved the offset of an in-flow box only; its float branch built the
float's location from the float context and its margins, so a float with
`position: relative; top: -550px` stayed where it was placed, where Chrome
158 moves it, and a scroller's scrollable overflow never reached it (the
upstream WPT test `css/css-overflow/float-with-relpos-and-transform.html`
measures a 100 × 625 scrollable area in Chrome, 100 × 100 in Viper before
the patch).

- **The patch.** `relative_offset` holds the in-flow branch's resolution,
  moved, unchanged: zero unless the item is relatively positioned; `top`,
  or minus `bottom`; `left`, or minus `right`, in a left-to-right
  container, minus `right`, or `left`, in a right-to-left one; percentages
  against the containing block's content size, a vertical percentage with
  no definite height counting as `auto`. The in-flow branch calls it where
  it resolved the offset itself. The float branch calls it after the float
  context has placed the float's margin box, and adds it to the float's
  output location, before its scrollable-overflow contribution is taken;
  the float context keeps the unmoved margin box.
- **Tests.** `float_relative_offset::a_relative_float_moves_and_what_follows_stays`
  (the float at (10, 20), a second float at x 50, a flow root at x 100 and
  a cleared block at y 50, and the scroller's overflow reaching 70),
  `left_wins_in_ltr_right_in_rtl_and_top_over_bottom`,
  `percentages_resolve_against_the_containing_block` and
  `the_scrollable_overflow_follows_the_moved_float` each fail without the
  patch, where the float stays at its placed position.
- **Upstream.** Upstream `main` has the same float branch.

### `stretch-fallback-unsafe`

`src/compute/common/alignment.rs`, `apply_alignment_fallback`, taken from
upstream `1009534e10a99b71d1ce3e5ce57e95684c0edb2a` (DioxusLabs/taffy #1363,
"Flexbox: fall back from stretch to flex-start, not start, when lines
overflow"), which 0.15.0 predates. CSS Flexbox 1 §8.4 says an overflowing
`align-content: stretch` "falls back to flex-start", where `space-between`
falls back to *safe* `flex-start` and `space-around` / `space-evenly` to
*safe* `center`. Taffy gave `stretch` the safe fallback too, and a safe
alignment that overflows becomes `start`. For `flex-wrap: wrap-reverse`,
`flex-start` is the cross end, so Chrome 158 packs overflowing lines from
the bottom of a row container and lets them overflow upward (a padded
100px scroller's `scrollTop` runs from −80 to 0), where Taffy put them at
the top and let them overflow downward (Viper issue #6148's step 0).

- **The patch.** `stretch` falls back to `flex-start` with its own safety
  (none can be written, so unsafe); `space-between` keeps `(flex-start,
  safe)` and `space-around` / `space-evenly` `(center, safe)`, as the
  specification's table gives them. Only flex layout can tell the two
  apart: a grid's or a block container's `flex-start` is `start`, also in a
  right-to-left grid, which reverses both alike. In flex layout it also
  moves an explicit `justify-content: stretch` (which behaves as
  `flex-start`) under `row-reverse` / `column-reverse` with overflowing
  items to the main end, as `normal` already was.
- **Tests.** Upstream's four Chrome fixtures and their sixteen xml tests
  (`tests/xml/mod.rs`), and
  `stretch_fallback_unsafe::overflowing_wrap_reverse_lines_overflow_toward_the_cross_start`
  (a row's lines at y −50 and −80, a column's at x −50 and −80, for
  `normal` and `stretch`), which fails without the patch, and
  `space_between_keeps_its_safe_fallback`, which passes with and without
  it. Upstream's `CHANGELOG.md` entry is not taken.
- **Upstream.** Fixed on `main` by the commit above; the patch is dropped
  at the rebase onto a release that has it.

### `justify-stretch-flex-start`

`src/compute/flexbox.rs`, where the container's `justify-content` is
resolved. CSS Box Alignment 3 §5.1 says `stretch` behaves as `flex-start`
in a flex container's main axis. Upstream resolves `normal` to
`flex-start` there, but leaves an explicit `stretch` to
`compute_alignment_offset`, which gives `stretch` an offset of 0 whatever
the direction, so a `row-reverse` container packed its items at the left
instead of its main end (Chrome 158: two 30px items of a 100px
`row-reverse` row at x 70 and 40; Taffy 30 and 0; WPT's
`css/css-flexbox/flexbox_justifycontent-stretch.html` checks a forward row
only). Upstream `main` has the same resolution.

- **The patch.** An explicit `stretch` is resolved to `flex-start` with its
  own safety, beside `normal`.
- **Tests.**
  `justify_stretch_flex_start::a_stretch_justified_reversed_container_packs_at_its_main_end`
  (a reversed row and column at 70 and 40, as `flex-start`; a forward row
  at 0 and 30) fails without the patch.
- **Upstream.** Viper's own; a report waits for the owner's own words.

## Upstream work evaluated

Upstream work in progress read on 2026-10-17 for these patches (upstream
`main` had no commit on them):

- `eb2c9e1a69e9bf79870758535c2920ccbcee4961`: taken, as the first commit of
  `flex-aspect-ratio`.
- `4fe98fa9` (`grid-aspect-ratio-height`): a grid container's own aspect
  ratio; no Viper register entry names it. Not taken.
- `a9d478ca` (floats shrink-to-fit): left for Viper's float work. Not taken.
  Read again on 2026-11-17 for `shrink-to-fit-percentages`: it passes a
  float's fit-content width as a known width, which would resolve its
  children's percentages too, at the cost of measuring each float twice.
  Still not taken.

Read on 2026-10-19 for `last-baseline`:

- `2d469f25069288b023717e112dc7f4423bf6d0ad` (containers' last baselines,
  1 commit) and `bbea180faea4baa11d66b64e6fbd1b837d619829` to
  `7846613e2c27538ff5b586dafc0e5673d0986c85` (the alignment, 4 commits),
  on a base 59 commits older than 0.15.0: adapted, not cherry-picked (they conflict in
  `src/compute/block.rs`, and 0.15.0 still resolves the grid's
  first-baseline shims while the columns are sized). Their test fixtures,
  `CHANGELOG.md` and yoga benchmark helpers are not taken.
- The same work's later fixes, up to
  `c568fe05c3ebf9f3025e829639d7ec62d23ad032` (9 commits): read for cases;
  its rules for reversed directions (the main-end item) and for the grid's
  end-most row are part of the patch. Not taken as commits.

## Rebase procedure (fork side)

Viper's ADR 0028 holds the whole procedure; these are its fork-side steps.

1. **Trigger.** A new Taffy release that Viper adopts; a soundness fix may
   trigger one earlier.
2. **Verify the base**: the published `.crate` SHA-256 against the crates.io
   index, its `.cargo_vcs_info.json` naming the release commit, and its
   unpacked sources identical to that commit, apart from the files generated
   at packaging time. Record the result in the "Base" section.
3. **Create the branch** `viper/taffy-<version>` at that commit and
   cherry-pick the patch commits in ledger order, keeping the markers. A
   patch that upstream made unnecessary is retired: its row moves to a
   "Retired" table with the upstream commit, and its Viper proof must still
   pass without it. A patch that no longer applies is reworked as a new
   commit with the same id.
4. **Test.** `cargo test` in the fork and each patch's fork tests. Update
   this file: `Base:`, `Branch:`, the base, the ledger and the rebase log,
   with conflicts and effort in hours.
5. **Review.** An independent review of
   `git range-diff <old base>..<old pin> <new base>..<new pin>`.
6. **Push the new branch.** Never force-push; never delete a branch that
   holds a commit any Viper revision pins.

## Rebase log

| Date | From → to | Patches carried / retired | Conflicts | Effort (hours) | Reviewer | Viper PR |
| --- | --- | --- | --- | --- | --- | --- |

## Pin log

Each Viper revision that moves its pin to this branch.

| Viper task | Pinned commit | Change |
| --- | --- | --- |
| V13b-2c1 | `3a41d2dc0942002d7f3ff3c876a0269cd4b885e8` | this ledger only |
| V13b-2c2 | `4241e09fc1543e4aecefb15a8038d56b7625ba77` | `grid-fr-carry`, `grid-baseline-margin`, `flex-aspect-ratio` |
| V13c-1-c3b | `66999e06cb9d957facb28782db6ea1e5977a4a62` | `last-baseline` |
| V10b-10s | `ec90f57687866cc4e54054147d7629f29a941bdc` | `size-containment`, `scroll-last-baseline` |
| V13b-2i1a | the last commit of the range that adds this row | `layout-float-alias` |
| V13b-2i1b | the last commit of the range that adds this row | `layout-f64` |
| V13b-2f3a | the last commit of the range that adds this row | `subgrid-placement` |
| V13b-2f3b | the last commit of the range that adds this row | `subgrid-sizing` |
| V13b-2f3c | the last commit of the range that adds this row | `subgrid-own-tracks` |
| TAFFY-FLOAT-SEGMENTS | the last commit of the range that adds this row | `float-beside-earlier-float` |
| L1-FLOATS-2 | the last commit of the range that adds this row | `shrink-to-fit-percentages` |
| L1-CAPTION-CALC-1 | the last commit of the range that adds this row | `indefinite-calc-percentage` |
| L1-ASPECT-RATIO-2 | the last commit of the range that adds this row | `aspect-ratio-layout-unit`, `aspect-ratio-limits`, `aspect-ratio-content-minimum` |
| INLINE-GRID-SHRINK-TO-FIT-1 | the last commit of the range that adds this row | `grid-first-baseline-own` |
| TAFFY-FLEX-RATIO-ONLY-BASIS-1 | the last commit of the range that adds this row | `flex-replaced-containing-width` |
| TAFFY-GRID-PERCENT-HEIGHT-BASIS-1 | the last commit of the range that adds these rows | `grid-size-rerun-columns`, `grid-compressible-inline-only` |
| LAYOUT-FLEX-REPLACED-BASIS-UNCLAMPED-1 | the last commit of the range that adds this row | `flex-basis-own-cross-limits` |
| LAYOUT-REPLACED-TRANSFERRED-MAX-1 | the last commit of the range that adds these rows | `grid-size-rerun-unstretched`, `grid-transferred-min-not-specified`, `block-intrinsic-percent-height`, `flex-definite-cross-own-limits` |
| LAYOUT-FLOAT-RELATIVE-OFFSET-1 | the last commit of the range that adds this row | `float-relative-offset` |
| TAFFY-ALIGN-CONTENT-STRETCH-FALLBACK-1 | the last commit of the range that adds these rows | `stretch-fallback-unsafe`, `justify-stretch-flex-start` |
| LAYOUT-REPLACED-MINMAX-RATIO-1 | the last commit of the range that adds this row | `aspect-ratio-limits` (positioned boxes, flex and grid items), `grid-compressible-inline-only` (a percentage width after the rows are sized) |
