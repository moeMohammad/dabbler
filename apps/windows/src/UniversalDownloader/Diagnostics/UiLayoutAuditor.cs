using System.Globalization;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using UniversalDownloader.Views;
using Windows.Foundation;

namespace UniversalDownloader.Diagnostics;

internal sealed record LayoutViolation(
    string Code,
    string Severity,
    string Element,
    string Details);

internal sealed record LayoutAuditResult(
    string ScenarioName,
    int RequestedWidthDip,
    int RequestedHeightDip,
    double ActualRootWidthDip,
    double ActualRootHeightDip,
    double RasterizationScale,
    bool Clamped,
    bool SidebarOpen,
    string SidebarMode,
    string Theme,
    string ScreenshotFile,
    IReadOnlyList<LayoutViolation> Violations);

internal static class UiLayoutAuditor
{
    private const double Epsilon = 1.5;
    private const double TextClipTolerance = 2.5;
    private const double InlineSidebarBreakpointDip = 820.0;

    public static List<LayoutViolation> AuditMainShell(
        FrameworkElement root,
        MainPage page,
        bool expectSidebarOpen)
    {
        var violations = new List<LayoutViolation>();
        var rootWidth = root.ActualWidth;
        var rootHeight = root.ActualHeight;

        if (rootWidth <= 0 || rootHeight <= 0)
        {
            violations.Add(new LayoutViolation(
                "ZERO_ROOT_SIZE",
                "Error",
                "RootGrid",
                $"Root has invalid bounds {rootWidth:F1}x{rootHeight:F1}."));
            return violations;
        }

        AuditSidebarInvariants(page, expectSidebarOpen, violations);

        // Unified Titlebar / Header caption-button clearance check
        var actionsRect = GetBoundsInRoot(page.HeaderActionsPanelControl, root);
        var maxHeaderRight = rootWidth - page.CaptionButtonsRightInsetDip + Epsilon;
        if (actionsRect.Right > maxHeaderRight)
        {
            violations.Add(new LayoutViolation(
                "HEADER_OVERLAPS_CAPTION_BUTTONS",
                "Error",
                "HeaderActionsPanel",
                $"Header actions right ({actionsRect.Right:F1}) intrudes into native caption buttons region (max {maxHeaderRight:F1})."));
        }

        if (actionsRect.Left < 70.0)
        {
            violations.Add(new LayoutViolation(
                "HEADER_CROWDING_TITLE",
                "Error",
                "HeaderActionsPanel",
                $"Header actions left ({actionsRect.Left:F1}) crowds or overlaps the 'Dabbler' title text."));
        }

        AuditScrollViewerHorizontalOverflow(page.MainScrollViewerControl, "MainScrollViewer", violations);
        AuditMainColumnCentering(root, page, violations);

        // Determine active interactive layer (when overlay backdrop is visible, audit main and sidebar layers separately)
        var overlayActive = page.OverlayBackdropControl.Visibility == Visibility.Visible;
        var sidebarOpen = page.SidebarHostControl.Visibility == Visibility.Visible;

        AuditSubtree(
            root: root,
            scope: root,
            clipBoundsInRoot: new Rect(0, 0, rootWidth, rootHeight),
            excludeSubtree: sidebarOpen ? page.SidebarHostControl : null,
            layerName: "MainShell",
            violations: violations);

        if (sidebarOpen)
        {
            var sidebarRect = GetBoundsInRoot(page.SidebarHostControl, root);
            if (sidebarRect.Left < -Epsilon || sidebarRect.Right > rootWidth + Epsilon ||
                sidebarRect.Top < -Epsilon || sidebarRect.Bottom > rootHeight + Epsilon)
            {
                violations.Add(new LayoutViolation(
                    "SIDEBAR_OUT_OF_BOUNDS",
                    "Error",
                    "SidebarHost",
                    $"SidebarHost rect {Fmt(sidebarRect)} exceeds root {rootWidth:F1}x{rootHeight:F1}."));
            }

            if (overlayActive && sidebarRect.Left < 38.0)
            {
                violations.Add(new LayoutViolation(
                    "OVERLAY_NO_DISMISS_MARGIN",
                    "Error",
                    "SidebarHost",
                    $"Overlay sidebar left edge is {sidebarRect.Left:F1} DIPs (< 38 DIPs light-dismiss margin)."));
            }

            AuditSubtree(
                root: root,
                scope: page.SidebarHostControl,
                clipBoundsInRoot: sidebarRect,
                excludeSubtree: null,
                layerName: "Sidebar",
                violations: violations);

            // Check ListView scrollbar overlap with row trailing buttons in sidebar
            AuditListViewScrollbarOverlap(root, page.SidebarHostControl, violations);
        }

        return violations;
    }

    public static List<LayoutViolation> AuditOpenDialog(
        FrameworkElement root,
        XamlRoot xamlRoot,
        bool expectToolsTab)
    {
        var violations = new List<LayoutViolation>();
        var rootWidth = root.ActualWidth;
        var rootHeight = root.ActualHeight;
        var popups = VisualTreeHelper.GetOpenPopupsForXamlRoot(xamlRoot);

        ContentDialog? dialog = null;
        foreach (var popup in popups)
        {
            dialog = FindDescendant<ContentDialog>(popup.Child);
            if (dialog is not null)
            {
                break;
            }
        }

        if (dialog is null)
        {
            violations.Add(new LayoutViolation(
                "DIALOG_NOT_FOUND",
                "Error",
                "SettingsDialog",
                "Expected open ContentDialog popup in XamlRoot, but none was found."));
            return violations;
        }

        // Verify expected Settings tab is actually visible
        var generalPanel = FindDescendantByName<FrameworkElement>(dialog, "GeneralPanel");
        var toolsPanel = FindDescendantByName<FrameworkElement>(dialog, "ToolsPanel");
        if (expectToolsTab)
        {
            if (toolsPanel is null || toolsPanel.Visibility != Visibility.Visible)
            {
                violations.Add(new LayoutViolation(
                    "WRONG_DIALOG_TAB",
                    "Error",
                    "SettingsDialog.ToolsPanel",
                    "Expected Tools tab to be active and visible, but it was collapsed."));
            }
        }
        else if (generalPanel is null || generalPanel.Visibility != Visibility.Visible)
        {
            violations.Add(new LayoutViolation(
                "WRONG_DIALOG_TAB",
                "Error",
                "SettingsDialog.GeneralPanel",
                "Expected General tab to be active and visible, but it was collapsed."));
        }

        // Find the inner dialog chrome border ("BackgroundElement") for true dialog frame bounds
        var dialogFrame = FindDescendantByName<FrameworkElement>(dialog, "BackgroundElement") ?? dialog;
        var dialogRect = GetBoundsInRoot(dialogFrame, root);

        if (dialogRect.Left < -Epsilon || dialogRect.Right > rootWidth + Epsilon ||
            dialogRect.Top < -Epsilon || dialogRect.Bottom > rootHeight + Epsilon)
        {
            violations.Add(new LayoutViolation(
                "DIALOG_EXCEEDS_WINDOW",
                "Error",
                "SettingsDialog",
                $"Dialog frame {Fmt(dialogRect)} exceeds window {rootWidth:F1}x{rootHeight:F1}."));
        }

        // Verify dialog ScrollViewers have zero horizontal overflow and no vertical scrollbar overlap
        foreach (var sv in FindAllDescendants<ScrollViewer>(dialogFrame))
        {
            if (sv.HorizontalScrollBarVisibility == ScrollBarVisibility.Disabled)
            {
                AuditScrollViewerHorizontalOverflow(sv, Describe(sv), violations);
            }

            AuditScrollbarGutter(
                root,
                sv,
                FindAllDescendants<FrameworkElement>(sv).Where(IsTopLevelInteractiveControl),
                "DIALOG_SCROLLBAR_OVERLAP",
                "Dialog control",
                violations);
        }

        AuditSubtree(
            root: root,
            scope: dialogFrame,
            clipBoundsInRoot: new Rect(
                Math.Max(0, dialogRect.Left),
                Math.Max(0, dialogRect.Top),
                Math.Max(0, Math.Min(rootWidth, dialogRect.Right) - Math.Max(0, dialogRect.Left)),
                Math.Max(0, Math.Min(rootHeight, dialogRect.Bottom) - Math.Max(0, dialogRect.Top))),
            excludeSubtree: null,
            layerName: "SettingsDialog",
            violations: violations);

        return violations;
    }

    private static void AuditSidebarInvariants(
        MainPage page,
        bool expectSidebarOpen,
        List<LayoutViolation> violations)
    {
        var workbenchWidth = page.WorkbenchRootControl.ActualWidth;
        var sidebarHost = page.SidebarHostControl;
        var backdrop = page.OverlayBackdropControl;
        var inlineColWidth = page.InlineSidebarColumnDef.ActualWidth;

        if (!expectSidebarOpen)
        {
            if (sidebarHost.Visibility != Visibility.Collapsed)
            {
                violations.Add(new LayoutViolation("SIDEBAR_STILL_VISIBLE", "Error", "SidebarHost", "Expected sidebar collapsed."));
            }

            if (backdrop.Visibility != Visibility.Collapsed)
            {
                violations.Add(new LayoutViolation("BACKDROP_STILL_VISIBLE", "Error", "OverlayBackdrop", "Expected backdrop collapsed."));
            }

            if (inlineColWidth > 0.5)
            {
                violations.Add(new LayoutViolation("INLINE_COL_NOT_ZERO", "Error", "InlineSidebarColumn", $"Expected width 0 when closed, got {inlineColWidth:F1}."));
            }

            return;
        }

        if (sidebarHost.Visibility != Visibility.Visible)
        {
            violations.Add(new LayoutViolation("SIDEBAR_NOT_VISIBLE", "Error", "SidebarHost", "Expected sidebar visible when open."));
            return;
        }

        var expectInline = workbenchWidth >= InlineSidebarBreakpointDip;
        if (expectInline)
        {
            if (backdrop.Visibility != Visibility.Collapsed)
            {
                violations.Add(new LayoutViolation("BACKDROP_VISIBLE_IN_INLINE", "Error", "OverlayBackdrop", $"Backdrop should be collapsed at width {workbenchWidth:F1} (>= {InlineSidebarBreakpointDip})."));
            }

            if (inlineColWidth < 279.0)
            {
                violations.Add(new LayoutViolation("INLINE_COL_TOO_NARROW", "Error", "InlineSidebarColumn", $"Inline sidebar column width is {inlineColWidth:F1} DIPs (< 280)."));
            }

            var mainRect = GetBoundsInRoot(page.MainScrollViewerControl, page.WorkbenchRootControl);
            var sideRect = GetBoundsInRoot(sidebarHost, page.WorkbenchRootControl);
            if (mainRect.Right > sideRect.Left + Epsilon)
            {
                violations.Add(new LayoutViolation(
                    "INLINE_SIDEBAR_OVERLAP",
                    "Error",
                    "MainScrollViewer/SidebarHost",
                    $"Main pane right ({mainRect.Right:F1}) overlaps inline sidebar left ({sideRect.Left:F1})."));
            }
        }
        else
        {
            if (backdrop.Visibility != Visibility.Visible)
            {
                violations.Add(new LayoutViolation("BACKDROP_MISSING_IN_OVERLAY", "Error", "OverlayBackdrop", $"Expected light-dismiss backdrop visible at width {workbenchWidth:F1} (< {InlineSidebarBreakpointDip})."));
            }

            if (inlineColWidth > 0.5)
            {
                violations.Add(new LayoutViolation("INLINE_COL_NONZERO_IN_OVERLAY", "Error", "InlineSidebarColumn", $"Expected inline column 0 in overlay mode, got {inlineColWidth:F1}."));
            }
        }
    }

    /// <summary>The capture column must sit in the middle of the main pane, whatever its content's natural width.</summary>
    private static void AuditMainColumnCentering(
        FrameworkElement root,
        MainPage page,
        List<LayoutViolation> violations)
    {
        var pane = GetBoundsInRoot(page.MainScrollViewerControl, root);
        var column = GetBoundsInRoot(page.MainContentStackControl, root);
        var leftGap = column.Left - pane.Left;
        var rightGap = pane.Right - column.Right;
        if (Math.Abs(leftGap - rightGap) > 2.0 * Epsilon)
        {
            violations.Add(new LayoutViolation(
                "MAIN_COLUMN_OFF_CENTER",
                "Error",
                "MainContentStack",
                $"Capture column gaps differ: left {leftGap:F1} DIPs, right {rightGap:F1} DIPs."));
        }
    }

    private static void AuditScrollViewerHorizontalOverflow(
        ScrollViewer sv,
        string name,
        List<LayoutViolation> violations)
    {
        if (sv.ViewportWidth > 0 && sv.ExtentWidth > sv.ViewportWidth + 2.0)
        {
            violations.Add(new LayoutViolation(
                "HORIZONTAL_OVERFLOW",
                "Error",
                name,
                $"ScrollViewer horizontal extent ({sv.ExtentWidth:F1}) exceeds viewport ({sv.ViewportWidth:F1}) by {sv.ExtentWidth - sv.ViewportWidth:F1} DIPs."));
        }
    }

    private static void AuditListViewScrollbarOverlap(
        FrameworkElement root,
        FrameworkElement sidebarHost,
        List<LayoutViolation> violations)
    {
        var listView = FindDescendant<ListView>(sidebarHost);
        if (listView is null || listView.Visibility != Visibility.Visible)
        {
            return;
        }

        if (FindDescendant<ScrollViewer>(listView) is { } sv)
        {
            AuditScrollbarGutter(
                root,
                sv,
                FindAllDescendants<Button>(listView),
                "SCROLLBAR_OVERLAPS_ACTION",
                "Row action",
                violations);
        }
    }

    /// <summary>
    /// When a ScrollViewer scrolls vertically, reports the first visible control that sits in the
    /// scrollbar gutter on its right edge.
    /// </summary>
    private static void AuditScrollbarGutter(
        FrameworkElement root,
        ScrollViewer sv,
        IEnumerable<FrameworkElement> controls,
        string code,
        string subject,
        List<LayoutViolation> violations)
    {
        if (sv.ScrollableHeight <= 1.0)
        {
            return;
        }

        var svRect = GetBoundsInRoot(sv, root);
        var scrollbar = FindDescendantByName<ScrollBar>(sv, "VerticalScrollBar");
        var gutterWidth = scrollbar is { Visibility: Visibility.Visible, ActualWidth: > 0 }
            ? Math.Max(10.0, scrollbar.ActualWidth)
            : 12.0;

        foreach (var control in controls)
        {
            if (!IsEffectivelyVisible(control, sv))
            {
                continue;
            }

            var rect = GetBoundsInRoot(control, root);
            if (rect.Bottom <= svRect.Top || rect.Top >= svRect.Bottom)
            {
                continue;
            }

            if (rect.Right > svRect.Right - gutterWidth + 2.0)
            {
                violations.Add(new LayoutViolation(
                    code,
                    "Warning",
                    Describe(control),
                    $"{subject} right ({rect.Right:F1}) intrudes into vertical scrollbar gutter (SV right={svRect.Right:F1}, gutter={gutterWidth:F1})."));
                break;
            }
        }
    }

    private static void AuditSubtree(
        FrameworkElement root,
        DependencyObject scope,
        Rect clipBoundsInRoot,
        DependencyObject? excludeSubtree,
        string layerName,
        List<LayoutViolation> violations)
    {
        var interactiveBoxes = new List<(FrameworkElement Element, Rect Bounds, ScrollViewer? ScrollHost)>();
        var queue = new Queue<(DependencyObject Node, ScrollViewer? ScrollHost, bool InsideHorizontalScroll)>();
        queue.Enqueue((scope, null, false));

        while (queue.Count > 0)
        {
            var (node, scrollHost, insideHScroll) = queue.Dequeue();
            if (ReferenceEquals(node, excludeSubtree))
            {
                continue;
            }

            if (node is UIElement ui)
            {
                if (ui.Visibility != Visibility.Visible || ui.Opacity <= 0.01)
                {
                    continue;
                }
            }

            var currentScroll = scrollHost;
            var currentHScroll = insideHScroll;
            if (node is ScrollViewer sv)
            {
                currentScroll = sv;
                if (sv.HorizontalScrollBarVisibility != ScrollBarVisibility.Disabled)
                {
                    currentHScroll = true;
                }
            }

            if (node is FrameworkElement fe)
            {
                var isTopLevelInteractive = IsTopLevelInteractiveControl(fe);
                if (isTopLevelInteractive)
                {
                    var rect = GetBoundsInRoot(fe, root);
                    CheckInteractiveControl(fe, rect, clipBoundsInRoot, currentScroll, root, layerName, violations);
                    interactiveBoxes.Add((fe, rect, currentScroll));
                }

                // Check visible non-wrapping, non-ellipsized TextBlocks
                if (fe is TextBlock tb && !currentHScroll)
                {
                    CheckTextBlockClipping(tb, root, clipBoundsInRoot, currentScroll, layerName, violations);
                }

                // Do not descend into TextBox/NumberBox/ToggleSwitch/ComboBox/ScrollBar template internals for interactive checks
                if (fe is TextBox textBox)
                {
                    if (string.Equals(textBox.Name, "UrlTextBox", StringComparison.Ordinal))
                    {
                        var builtInDelete = FindDescendantByName<Button>(textBox, "DeleteButton");
                        if (builtInDelete is { Visibility: Visibility.Visible, ActualWidth: > 1.0, Opacity: > 0.01 })
                        {
                            violations.Add(new LayoutViolation(
                                "DUPLICATE_CLEAR_BUTTON",
                                "Error",
                                "UrlTextBox.DeleteButton",
                                $"Built-in TextBox DeleteButton is visibly rendered ({builtInDelete.ActualWidth:F1}px wide) alongside custom Clear URL button."));
                        }
                    }

                    continue;
                }

                if (fe is NumberBox or ToggleSwitch or ComboBox or ScrollBar or ProgressBar or ProgressRing)
                {
                    continue;
                }
            }

            var childCount = VisualTreeHelper.GetChildrenCount(node);
            for (var i = 0; i < childCount; i++)
            {
                var child = VisualTreeHelper.GetChild(node, i);
                queue.Enqueue((child, currentScroll, currentHScroll));
            }
        }

        // Pairwise overlap detection among visible interactive controls in the same layer,
        // clipping each scrollable control's effective hit rect to its ScrollViewer viewport.
        for (var i = 0; i < interactiveBoxes.Count; i++)
        {
            var (elA, rawRectA, svA) = interactiveBoxes[i];
            var rectA = svA is not null ? IntersectRect(rawRectA, GetBoundsInRoot(svA, root)) : rawRectA;
            if (rectA.Width < 2 || rectA.Height < 2)
            {
                continue;
            }

            for (var j = i + 1; j < interactiveBoxes.Count; j++)
            {
                var (elB, rawRectB, svB) = interactiveBoxes[j];
                var rectB = svB is not null ? IntersectRect(rawRectB, GetBoundsInRoot(svB, root)) : rawRectB;
                if (rectB.Width < 2 || rectB.Height < 2)
                {
                    continue;
                }

                if (IsAncestorOf(elA, elB) || IsAncestorOf(elB, elA))
                {
                    continue;
                }

                var overlap = IntersectRect(rectA, rectB);
                if (overlap.Width > 2.5 && overlap.Height > 2.5)
                {
                    violations.Add(new LayoutViolation(
                        "CONTROL_OVERLAP",
                        "Error",
                        $"{Describe(elA)} <-> {Describe(elB)}",
                        $"[{layerName}] Controls overlap by {overlap.Width:F1}x{overlap.Height:F1} DIPs ({Fmt(rectA)} vs {Fmt(rectB)})."));
                }
            }
        }
    }

    private static void CheckInteractiveControl(
        FrameworkElement fe,
        Rect rect,
        Rect clipBounds,
        ScrollViewer? scrollHost,
        FrameworkElement root,
        string layerName,
        List<LayoutViolation> violations)
    {
        var label = Describe(fe);

        if (fe is TextBox)
        {
            if (rect.Width < 60.0 || rect.Height < 20.0)
            {
                violations.Add(new LayoutViolation(
                    "CRUSHED_INPUT",
                    "Error",
                    label,
                    $"[{layerName}] Input box is too small: {rect.Width:F1}x{rect.Height:F1} DIPs."));
            }
        }
        else if (rect.Width < 20.0 || rect.Height < 20.0)
        {
            violations.Add(new LayoutViolation(
                "CRUSHED_CONTROL",
                "Error",
                label,
                $"[{layerName}] Interactive control is too small: {rect.Width:F1}x{rect.Height:F1} DIPs."));
        }

        // Horizontal clipping check against layer clip bounds & ScrollViewer horizontal bounds
        var hBounds = ClipHorizontally(clipBounds, scrollHost, root);
        if (rect.Left < hBounds.Left - Epsilon || rect.Right > hBounds.Right + Epsilon)
        {
            violations.Add(new LayoutViolation(
                "HORIZONTAL_CLIP",
                "Error",
                label,
                $"[{layerName}] Control {Fmt(rect)} clips horizontally outside [{hBounds.Left:F1}..{hBounds.Right:F1}]."));
        }

        // Vertical clipping check when NOT inside a vertical ScrollViewer
        if (scrollHost is null)
        {
            if (rect.Top < clipBounds.Top - Epsilon || rect.Bottom > clipBounds.Bottom + Epsilon)
            {
                violations.Add(new LayoutViolation(
                    "VERTICAL_CLIP",
                    "Error",
                    label,
                    $"[{layerName}] Non-scrollable control {Fmt(rect)} clips vertically outside [{clipBounds.Top:F1}..{clipBounds.Bottom:F1}]."));
            }
        }
    }

    private static void CheckTextBlockClipping(
        TextBlock tb,
        FrameworkElement root,
        Rect clipBounds,
        ScrollViewer? scrollHost,
        string layerName,
        List<LayoutViolation> violations)
    {
        if (string.IsNullOrWhiteSpace(tb.Text))
        {
            return;
        }

        // Also enforce zero ellipsis truncation on critical sidebar row status labels ("Downloading 64%", "Completed", "Failed")
        var isCriticalStatusLabel = string.Equals(tb.Name, "RowStatusTextBlock", StringComparison.Ordinal);
        if (!isCriticalStatusLabel && (tb.TextTrimming != TextTrimming.None || tb.TextWrapping != TextWrapping.NoWrap))
        {
            return;
        }

        var rect = GetBoundsInRoot(tb, root);
        if (rect.Width <= 0 || rect.Height <= 0)
        {
            return;
        }

        // Measure intrinsic single-line width using a detached TextBlock (zero side effects on live layout)
        var probe = new TextBlock
        {
            Text = tb.Text,
            FontSize = tb.FontSize,
            FontWeight = tb.FontWeight,
            FontStyle = tb.FontStyle,
            FontFamily = tb.FontFamily,
            CharacterSpacing = tb.CharacterSpacing,
            TextWrapping = TextWrapping.NoWrap,
        };
        probe.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
        var intrinsicWidth = probe.DesiredSize.Width;

        if (intrinsicWidth > rect.Width + TextClipTolerance)
        {
            violations.Add(new LayoutViolation(
                "TEXT_TRUNCATED",
                "Error",
                $"TextBlock(\"{Trunc(tb.Text, 32)}\")",
                $"[{layerName}] Non-wrapping, non-ellipsized text needs {intrinsicWidth:F1} DIPs but only got {rect.Width:F1} DIPs."));
            return;
        }

        var hBounds = ClipHorizontally(clipBounds, scrollHost, root);
        if (rect.Left < hBounds.Left - Epsilon || rect.Right > hBounds.Right + Epsilon)
        {
            violations.Add(new LayoutViolation(
                "TEXT_OUT_OF_BOUNDS",
                "Error",
                $"TextBlock(\"{Trunc(tb.Text, 32)}\")",
                $"[{layerName}] TextBlock {Fmt(rect)} overflows container [{hBounds.Left:F1}..{hBounds.Right:F1}]."));
        }
    }

    private static bool IsTopLevelInteractiveControl(FrameworkElement fe) =>
        fe is Button or DropDownButton or CheckBox or TextBox or ComboBox or ToggleSwitch or NumberBox or SelectorBarItem;

    private static bool IsEffectivelyVisible(UIElement element, DependencyObject stopAt)
    {
        DependencyObject? cur = element;
        while (cur is not null && !ReferenceEquals(cur, stopAt))
        {
            if (cur is UIElement ui && (ui.Visibility != Visibility.Visible || ui.Opacity <= 0.01))
            {
                return false;
            }

            cur = VisualTreeHelper.GetParent(cur);
        }

        return true;
    }

    private static bool IsAncestorOf(DependencyObject ancestor, DependencyObject node)
    {
        var cur = VisualTreeHelper.GetParent(node);
        while (cur is not null)
        {
            if (ReferenceEquals(cur, ancestor))
            {
                return true;
            }

            cur = VisualTreeHelper.GetParent(cur);
        }

        return false;
    }

    private static Rect IntersectRect(Rect a, Rect b)
    {
        var left = Math.Max(a.Left, b.Left);
        var top = Math.Max(a.Top, b.Top);
        var right = Math.Min(a.Right, b.Right);
        var bottom = Math.Min(a.Bottom, b.Bottom);
        return right > left && bottom > top
            ? new Rect(left, top, right - left, bottom - top)
            : new Rect(left, top, 0, 0);
    }

    private static Rect ClipHorizontally(Rect clipBounds, ScrollViewer? scrollHost, FrameworkElement root)
    {
        if (scrollHost is null)
        {
            return clipBounds;
        }

        var svRect = GetBoundsInRoot(scrollHost, root);
        var left = Math.Max(clipBounds.Left, svRect.Left);
        var right = Math.Min(clipBounds.Right, svRect.Right);
        return new Rect(left, clipBounds.Top, Math.Max(0, right - left), clipBounds.Height);
    }

    private static Rect GetBoundsInRoot(FrameworkElement fe, UIElement root)
    {
        try
        {
            var transform = fe.TransformToVisual(root);
            var topLeft = transform.TransformPoint(new Point(0, 0));
            return new Rect(topLeft.X, topLeft.Y, fe.ActualWidth, fe.ActualHeight);
        }
        catch
        {
            return new Rect(0, 0, fe.ActualWidth, fe.ActualHeight);
        }
    }

    private static T? FindDescendant<T>(DependencyObject? root) where T : DependencyObject =>
        root is null ? null : FindAllDescendants<T>(root).FirstOrDefault();

    private static T? FindDescendantByName<T>(DependencyObject? root, string name) where T : FrameworkElement =>
        root is null ? null : FindAllDescendants<T>(root).FirstOrDefault(match => match.Name == name);

    private static List<T> FindAllDescendants<T>(DependencyObject root) where T : DependencyObject
    {
        var list = new List<T>();
        var queue = new Queue<DependencyObject>();
        queue.Enqueue(root);

        while (queue.Count > 0)
        {
            var cur = queue.Dequeue();
            if (cur is T match)
            {
                list.Add(match);
            }

            var count = VisualTreeHelper.GetChildrenCount(cur);
            for (var i = 0; i < count; i++)
            {
                queue.Enqueue(VisualTreeHelper.GetChild(cur, i));
            }
        }

        return list;
    }

    private static string Describe(FrameworkElement fe)
    {
        var autoName = AutomationProperties.GetName(fe);
        if (!string.IsNullOrWhiteSpace(autoName))
        {
            return $"{fe.GetType().Name}[\"{autoName}\"]";
        }

        if (!string.IsNullOrWhiteSpace(fe.Name))
        {
            return $"{fe.GetType().Name}#{fe.Name}";
        }

        if (fe is ContentControl { Content: string s } && !string.IsNullOrWhiteSpace(s))
        {
            return $"{fe.GetType().Name}(\"{Trunc(s, 28)}\")";
        }

        return fe.GetType().Name;
    }

    private static string Fmt(Rect r) =>
        string.Create(CultureInfo.InvariantCulture, $"({r.Left:F1},{r.Top:F1} {r.Width:F1}x{r.Height:F1} R={r.Right:F1} B={r.Bottom:F1})");

    private static string Trunc(string s, int max) =>
        s.Length <= max ? s : s[..(max - 1)] + "…";
}
