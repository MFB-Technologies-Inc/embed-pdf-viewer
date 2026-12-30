using EmbedPDF;
using EmbedPDF.Models;

namespace DocsSamples;

public static class Viewing
{
    public static async Task Install()
    {
        #region install
        await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
        {
            Interaction = true,
            Render = new RenderConfig(),
            Stage = new StageConfig
            {
                Settings = new StageSettingsPatch
                {
                    Zoom = new ZoomSpec.Mode(ZoomMode.FitWidth),
                    MaxZoom = 8,
                },
            },
        });
        #endregion
    }

    public static async Task Viewport(PdfViewer viewer, DocumentInfo document, double width, double height, double pixelRatio)
    {
        #region viewport
        using var stage = await viewer.GetStageAsync(document);

        // The first size that isn't empty places the document. Report every later one too.
        await stage.SetDevicePixelRatioAsync(pixelRatio);
        await stage.SetViewportSizeAsync(new PdfSize(width, height));

        foreach (var page in await stage.GetVisiblePagesAsync())
        {
            Console.WriteLine($"page {page.PageIndex + 1} at {page.ScreenX}, {page.ScreenY}, {page.Transform.ViewWidth} wide");
        }
        #endregion
    }

    public static async Task Layouts(StageCapability stage)
    {
        #region layouts
        // A book: two pages side by side, the first alone as a cover, turned one spread at a time.
        await stage.UpdateSettingsAsync(new StageSettingsPatch
        {
            Flow = StageFlow.Paged,
            Spread = StageSpreadMode.Even,
            Zoom = new ZoomSpec.Mode(ZoomMode.FitPage),
        });

        // A grid of pages 160 units wide, with as many columns as fit.
        await stage.UpdateSettingsAsync(new StageSettingsPatch
        {
            Flow = StageFlow.Continuous,
            Layout = StageLayout.Grid,
            Columns = new StageGridColumns.Auto(),
            Spread = StageSpreadMode.None,
            Zoom = new ZoomSpec.PageWidth(160),
        });

        // Back to the settings the viewer was created with.
        await stage.ResetSettingsAsync();
        #endregion
    }

    public static async Task Presentation(StageCapability stage)
    {
        #region presentation
        var center = new StageAlignValue.Named(StageAlign.Center);
        await stage.UpdateSettingsAsync(new StageSettingsPatch
        {
            Flow = StageFlow.Paged,
            Zoom = new ZoomSpec.Mode(ZoomMode.FitPage),
            ArrivalAlign = new StageArrivalAlignment(new StageArrivalAlignValue.Align(center), new StageArrivalAlignValue.Align(center)),
            ZoomAlign = new StageAlignmentValue(center, center),
            AnchorAlign = new StageAlignmentValue(center, center),
        });
        #endregion
    }

    public static async Task KeepColumn(StageCapability stage)
    {
        #region keep-column
        // The top of the next page, without moving sideways.
        await stage.NextPageAsync(new StageGoToOptions
        {
            ArrivalAlign = new StagePartialArrivalAlignment { X = new StageArrivalAlignValue.Keep() },
        });
        #endregion
    }

    #region pause
    /// <summary>Runs something once nothing restarted it for a while. Use it on the UI thread.</summary>
    sealed class Pause(TimeSpan length)
    {
        CancellationTokenSource? waiting;

        public async void Restart(Action done)
        {
            waiting?.Cancel();
            var mine = waiting = new CancellationTokenSource();
            await Task.Delay(length, mine.Token).ConfigureAwait(ConfigureAwaitOptions.SuppressThrowing | ConfigureAwaitOptions.ContinueOnCapturedContext);
            if (!mine.IsCancellationRequested) done();
        }
    }
    #endregion

    public static async Task QuietBar(StageCapability stage, Action<bool> showBar, Func<bool> barHasFocus, CancellationToken stop)
    {
        #region quiet-bar
        var reading = new Pause(TimeSpan.FromSeconds(2));
        await foreach (var change in stage.ObserveEvents(stop))
        {
            if (change is not StageEvent.CameraChanged) continue;
            showBar(true);
            reading.Restart(() => showBar(barHasFocus()));
        }
        #endregion
    }

    public static async Task CountViews(StageCapability stage, Action<PageRef> viewed, CancellationToken stop)
    {
        #region count-views
        var resting = new Pause(TimeSpan.FromSeconds(1));
        var events = stage.ObserveEvents(stop);

        // The page it opens at raises no event.
        if (await stage.GetCurrentPageAsync(stop) is { } first) resting.Restart(() => viewed(first));
        await foreach (var change in events)
        {
            if (change is StageEvent.PageChanged { Page: { } page }) resting.Restart(() => viewed(page));
        }
        #endregion
    }

    public static async Task PageField(StageCapability stage, string typed, Action<string> setLabel)
    {
        #region page-field
        var count = await stage.GetPageCountAsync();
        if (int.TryParse(typed, out var number) && number >= 1 && number <= count)
        {
            await stage.GoToPageIndexAsync(number - 1);
        }

        // "4-5 of 12". Read it again on every PageChanged and ZoomChanged.
        var pages = await stage.GetCurrentPagesAsync();
        setLabel($"{string.Join("-", pages.Select(page => page.Index + 1))} of {count}");
        #endregion
    }

    public static async Task ZoomMenu(StageCapability stage, Action<string, bool, Func<Task>> addItem)
    {
        #region zoom-menu
        var mode = await stage.GetZoomModeAsync();
        var percent = (int)Math.Round(await stage.GetZoomLevelAsync() * 100);

        foreach (var (text, fit) in new[] { ("Fit width", ZoomMode.FitWidth), ("Fit page", ZoomMode.FitPage) })
        {
            var chosen = mode is StageZoomMode.Mode current && current.Value == fit;
            addItem(text, chosen, () => stage.ZoomToAsync(new StageZoomTarget.Spec(new ZoomSpec.Mode(fit))));
        }
        foreach (var level in new[] { 50, 100, 150, 200 })
        {
            // While a fit is on, the level it happens to give isn't the user's choice.
            var chosen = mode is StageZoomMode.Custom && percent == level;
            addItem($"{level}%", chosen, () => stage.ZoomToAsync(new StageZoomTarget.Level(level / 100.0)));
        }
        #endregion
    }

    #region places
    /// <summary>A spot worth going to, with its area in page space.</summary>
    public sealed record Place(string Title, PageRef Page, PdfRect Area);

    static async Task ShowPlaceAsync(StageCapability stage, Place place, Action<Place> mark)
    {
        mark(place);
        await stage.RevealAsync(place.Page, new StageRevealOptions { Rect = place.Area, Zoom = new StageRevealZoom.FitWidth() });
    }
    #endregion

    public static Task Places(StageCapability stage, Place place, Action<Place> mark) => ShowPlaceAsync(stage, place, mark);

    public static async Task Contents(StageCapability stage, IReadOnlyList<PageInfo> pages, string clicked)
    {
        #region contents
        var contents = new Dictionary<string, PageDestination>
        {
            ["Introduction"] = new PageDestination.Fit(pages[0].Page),
            // Halfway down the page, at the zoom the reader has.
            ["Method"] = new PageDestination.Xyz(pages[1].Page, 0, pages[1].Height / 2, null),
            ["Figure 1"] = new PageDestination.FitR(pages[2].Page, 72, 120, 300, 200),
        };
        await stage.GoToDestinationAsync(contents[clicked]);
        #endregion
    }

    public static async Task Responsive(StageCapability stage)
    {
        #region responsive
        await stage.SetResponsiveRulesAsync(
        [
            new StageResponsiveRule(new StageBoxQuery { MaxWidth = 600 })
            {
                Name = "compact",
                Settings = new StageSettingsPatch { Padding = 4 },
            },
            new StageResponsiveRule(new StageBoxQuery { MinWidth = 1000, Orientation = StageOrientation.Landscape })
            {
                Name = "wide",
                Settings = new StageSettingsPatch { Spread = StageSpreadMode.Even },
            },
        ]);
        #endregion
    }

    public static async Task PageNumbers(StageCapability stage, Action<string, PdfRect> drawText)
    {
        #region page-numbers
        // Once. The sides you leave at 0 get no room.
        const double room = 24;
        await stage.UpdateSettingsAsync(new StageSettingsPatch { PageFrame = new PageFrameInsets(Top: 0, Right: 0, Bottom: room, Left: 0) });

        // Each time you draw.
        foreach (var page in await stage.GetVisiblePagesAsync())
        {
            var below = new PdfRect(page.ScreenX, page.ScreenY + page.Transform.ViewHeight, page.Transform.ViewWidth, room);
            drawText($"{page.PageIndex + 1}", below);
        }
        #endregion
    }

    public static async Task Overlay(
        StageCapability stage, ILookup<PageRef, PdfRect> boxes, Action<IReadOnlyList<PdfRect>> draw, CancellationToken stop)
    {
        #region overlay
        // Subscribe first, so a move during the first read isn't missed.
        var events = stage.ObserveEvents(stop);
        await PlaceAsync();
        await foreach (var change in events)
        {
            if (change is StageEvent.CameraChanged) await PlaceAsync();
        }

        async Task PlaceAsync()
        {
            var placed = new List<PdfRect>();
            foreach (var page in await stage.GetVisiblePagesAsync(stop))
            {
                foreach (var box in boxes[page.Page])
                {
                    if (await stage.PageRectToViewportAsync(page.Page, box, stop) is { } rect) placed.Add(rect);
                }
            }
            draw(placed);
        }
        #endregion
    }

    public static async Task QuietReader()
    {
        #region quiet-reader
        await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
        {
            // Leave doc.text.copy out when nobody may copy.
            Scope =
            [
                "doc.open", "doc.render", "doc.text.search", "doc.text.select", "doc.text.copy",
                "doc.annotate.read", "doc.forms.read",
            ],
            Interaction = true,
            Render = new RenderConfig(),
            Search = new SearchConfig(),
            Selection = true,
            Stage = new StageConfig
            {
                Settings = new StageSettingsPatch { Spread = StageSpreadMode.Odd, Zoom = new ZoomSpec.Mode(ZoomMode.FitWidth) },
                Responsive =
                [
                    new StageResponsiveRule(new StageBoxQuery { MaxWidth = 700 })
                    {
                        Settings = new StageSettingsPatch { Spread = StageSpreadMode.None, Padding = 4 },
                    },
                ],
            },
        });
        #endregion
    }

    public static async Task Zoom(StageCapability stage, PdfPoint pointer)
    {
        #region zoom
        // Buttons step through round levels.
        if (await stage.CanZoomInAsync()) await stage.ZoomInAsync();

        // A fit stays in force: the page is fitted again when the viewport changes size.
        await stage.FitWidthAsync();

        // An exact level, and a factor that holds the point under the pointer still.
        await stage.ZoomToAsync(new StageZoomTarget.Level(1.5));
        await stage.ZoomByAsync(1.25, around: pointer);

        // The label and the fit button's state.
        var percent = Math.Round(await stage.GetZoomLevelAsync() * 100);
        var fitsWidth = await stage.GetZoomModeAsync() is StageZoomMode.Mode { Value: ZoomMode.FitWidth };
        #endregion
    }

    public static async Task ZoomBox(StageCapability stage, PdfPoint press, PdfPoint current, Action<PdfRect> drawBox)
    {
        #region zoom-box
        await stage.BeginZoomDragAsync(press);

        // Each move. The box is null until the drag is big enough to be one.
        await stage.MoveZoomDragAsync(current);
        if (await stage.GetZoomBoxAsync() is { } box) drawBox(box);

        // Release zooms into the box. A click with no box zooms one step.
        await stage.EndZoomDragAsync();
        #endregion
    }

    public static async Task Navigate(StageCapability stage, PageRef page)
    {
        #region navigate
        if (await stage.CanGoNextAsync()) await stage.NextPageAsync();
        await stage.PreviousPageAsync();
        await stage.GoToFirstPageAsync();

        // By position, counting from 0, or by page.
        await stage.GoToPageIndexAsync(4);
        await stage.GoToPageAsync(page, new StageGoToOptions { Behavior = StageScrollBehavior.Instant });
        #endregion
    }

    public static async Task Reveal(StageCapability stage, PageRef page, PdfRect area)
    {
        #region reveal
        // Scroll only as far as it takes to show the area.
        await stage.RevealAsync(page, new StageRevealOptions { Rect = area });

        // Zoom until the area fills the view.
        await stage.RevealAsync(page, new StageRevealOptions { Rect = area, Zoom = new StageRevealZoom.Fit() });

        // Keep the zoom, and put the middle of the area a third of the way down the view.
        await stage.RevealAsync(page, new StageRevealOptions
        {
            Rect = area,
            Zoom = new StageRevealZoom.Keep(),
            Anchor = new StageRevealAnchor { Y = new StageRevealAnchorValue.Fraction(1.0 / 3) },
        });
        #endregion
    }

    public static async Task PageLabel(StageCapability stage, Action<string> setLabel, CancellationToken cancellationToken)
    {
        #region page-label
        // Subscribe before the first read, so a change between the two isn't missed.
        var events = stage.ObserveEvents(cancellationToken);
        var count = await stage.GetPageCountAsync(cancellationToken);
        setLabel($"Page {await stage.GetCurrentPageIndexAsync(cancellationToken) + 1} of {count}");

        await foreach (var change in events)
        {
            if (change is StageEvent.PageChanged moved)
            {
                count = await stage.GetPageCountAsync(cancellationToken);
                setLabel($"Page {moved.PageIndex + 1} of {count}");
            }
        }
        #endregion
    }

    public static async Task Pointer(StageCapability stage, PdfPoint pointer)
    {
        #region pointer
        // The page under the pointer, and the point on it in page space. Null over a gap.
        if (await stage.GetPageAtAsync(pointer) is { } hit)
        {
            Console.WriteLine($"{hit.Point} on {hit.Page}");

            // The other way: where a point on the page is in the viewport now.
            var onScreen = await stage.PageToViewportAsync(hit.Page, hit.Point);
        }
        #endregion
    }

    public static async Task<bool> Wheel(StageCapability stage, double deltaX, double deltaY, bool zooms, PdfPoint pointer)
    {
        #region wheel
        if (zooms)
        {
            stage.ZoomAround(pointer, Math.Exp(deltaY / 400));
            return true;
        }

        // A negative delta moves toward the end of the document. False means the stage is at an
        // end and leaves this wheel to whatever scrolls around the viewer.
        return await stage.WheelByAsync(deltaX, deltaY, Environment.TickCount64);
        #endregion
    }

    public static async Task Drag(StageCapability stage, IReadOnlyList<PdfPoint> deltas, PdfPoint velocity)
    {
        #region drag
        // Press. Elastic lets the pages stretch past an edge and spring back.
        await stage.BeginGestureAsync(elastic: true);

        // Each move, in viewport units since the last one.
        foreach (var delta in deltas) stage.PanBy(delta.X, delta.Y);

        // Release, then glide at the finger's speed in units a second.
        await stage.EndGestureAsync();
        await stage.FlingAsync(velocity.X, velocity.Y);
        #endregion
    }

    public static async Task Scrollbar(StageCapability stage, double trackHeight, double top)
    {
        #region scrollbar
        var scroll = await stage.GetScrollMetricsAsync();
        var thumbHeight = trackHeight * Math.Min(1, scroll.ClientHeight / scroll.ScrollHeight);
        var thumbTop = trackHeight * scroll.ScrollTop / scroll.ScrollHeight;

        // Dragging the thumb to `top` on the track scrolls there with no animation.
        await stage.ScrollToAsync(new StageScrollToOptions
        {
            Top = top / trackHeight * scroll.ScrollHeight,
            Behavior = StageScrollBehavior.Instant,
        });
        #endregion
    }

    #region place-type
    /// <summary>Where a reader was, in a shape you can serialize.</summary>
    public sealed record ReadingPlace(int PageIndex, double X, double Y, double? Zoom);
    #endregion

    public static async Task<ReadingPlace> SavePlace(StageCapability stage)
    {
        #region save-place
        var view = await stage.GetViewpointAsync();
        var place = new ReadingPlace(
            view.Anchor.PageIndex, view.Anchor.Fx, view.Anchor.Fy,
            // Null means a fit: the restored view then uses its own zoom setting.
            view.Zoom is ZoomSpec.Level level ? level.Value : null);
        #endregion
        return place;
    }

    public static async Task RestorePlace(StageCapability stage, ReadingPlace place)
    {
        #region restore-place
        // The file can have fewer pages than it had last time.
        if (place.PageIndex >= 0 && place.PageIndex < await stage.GetPageCountAsync())
        {
            ZoomSpec zoom = place.Zoom is { } level
                ? new ZoomSpec.Level(level)
                : (await stage.GetSettingsAsync()).Zoom;
            await stage.GoToPageIndexAsync(place.PageIndex, new StageGoToOptions
            {
                Behavior = StageScrollBehavior.Instant,
                Viewpoint = new StageViewpoint(new ViewAnchor(place.PageIndex, place.X, place.Y), zoom),
            });
        }
        #endregion
    }

    public static async Task Destination(StageCapability stage, PageRef page)
    {
        #region destination
        // The page's top left corner at 200%. A null part of a destination keeps what the view has.
        await stage.GoToDestinationAsync(new PageDestination.Xyz(page, 0, 0, 2), StageScrollBehavior.Instant);

        // The place the view shows at this moment, to bookmark. It has no zoom, and during an
        // animated move it's a place on the way.
        var here = await stage.GetCurrentDestinationAsync();
        #endregion
    }

    public static async Task Rotate(StageCapability stage)
    {
        #region rotate
        // A quarter turn clockwise, and one back.
        await stage.RotateViewByAsync(90);
        await stage.RotateViewByAsync(-90);

        // Or an absolute turn.
        await stage.SetViewRotationAsync(180);
        #endregion
    }
}
