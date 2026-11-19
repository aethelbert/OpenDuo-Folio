"""Settings spread over both panels side by side (duoshell/hinge.py): the sidebar fills the
left panel and the hinge gap, its content stops at the hinge (a margin the gap wide), so the
page starts on the right panel and nothing is drawn under the gap. In landscape, on one panel,
or over stacked panels Settings keeps its own split (the owner). Pure.
"""

MIN_SIDEBAR = 240
MAX_SIDEBAR = 300


def sidebar_for(split) -> tuple[int, int, int]:
    """(minimum sidebar width, maximum sidebar width, margin at the sidebar's end)."""
    if not split.spanned or split.stacked:
        return (MIN_SIDEBAR, MAX_SIDEBAR, 0)
    width = split.first + split.gap
    return (width, width, split.gap)
