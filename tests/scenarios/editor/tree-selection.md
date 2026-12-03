# Selection-only tree rows

Applies to the shared platform row, Project and Database (issue #526).

1. Open Project and Database with several rows. Select A, then point at B's
   empty area, icon, label, and outside the tree. B keeps its normal background;
   A stays selected. Repeat without a selection where available.
2. Click B, then use Up/Down. Only the selected row has a selection highlight.
3. Focus an editor, then return to the tree. The selected row uses the inactive,
   then active selection color, without changing the selected item.
4. Mark a project folder excluded and tint a database source. Their normal
   backgrounds survive hover; the database tint shows through selection.
5. Narrow each panel and hover a clipped unselected label. Its continuation
   appears without a hover fill. Move onto the continuation, click it and
   double-click a folder. The continuation stays under the pointer; selection
   and expansion work. Chevrons still expand/collapse normally.
6. Hover an unrelated popup list or menu: its hover behavior is unchanged.

Automated coverage: ui `tree_row`, workbench `tree_rows`, db-ui `tree`.
