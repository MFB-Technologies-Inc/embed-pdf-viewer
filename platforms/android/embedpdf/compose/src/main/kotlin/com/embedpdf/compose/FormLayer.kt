package com.embedpdf.compose

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEvent
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.changedToDownIgnoreConsumed
import androidx.compose.ui.input.pointer.changedToUpIgnoreConsumed
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.node.CompositionLocalConsumerModifierNode
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.node.PointerInputModifierNode
import androidx.compose.ui.node.currentValueOf
import androidx.compose.ui.node.requireLayoutCoordinates
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalViewConfiguration
import androidx.compose.ui.platform.ViewConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import com.embedpdf.AnnotationRef
import com.embedpdf.FormChoiceOption
import com.embedpdf.FormFieldSettings
import com.embedpdf.FormFillControlChoice
import com.embedpdf.FormFillControlText
import com.embedpdf.FormFillControlToggle
import com.embedpdf.FormFillItem
import com.embedpdf.FormLayerMode
import com.embedpdf.FormPlaceholderAlign
import com.embedpdf.PageInfo
import com.embedpdf.StageVisiblePage
import com.embedpdf.models.FormLayerModel
import com.embedpdf.models.FormWidgetKey
import com.embedpdf.models.geometry
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin
import androidx.compose.ui.geometry.Rect as LocalRect
import androidx.compose.ui.geometry.Size as LocalSize
import com.embedpdf.Rect as PageRect

/**
 * The form fields of one page a stage shows: the viewer's highlighting over
 * each widget, and a control that takes the user's input.
 *
 * The page image already paints every field; the layer draws each widget's
 * chrome over it (its tint, its edge and its placeholder) and lays a control
 * over the box that writes through [model]. A text field shows an editor
 * once tapped, a [BasicTextField] that types into the model's draft, and
 * commits its text on the keyboard's Next, on the Done action or when it
 * loses focus. The editor tells the form when it gains and loses the focus,
 * so the keyboard's Next and Previous move the cursor on from there, into
 * the next editor; the model lends the form the boxes it moves it into. The
 * committed text stays drawn in the box, opaque, until [drawnRevision] moves
 * to an image asked for after the commit started, or, when the model was made
 * without the page's revisions, to any other image. If the page's new image
 * fails to render, the text stays in the box until a later image shows or the
 * page unloads, also after an undo. A checkbox, a radio, a button and a
 * signature or image box press on a tap; a dropdown opens a menu of its
 * options and a list box a dialog. A tap on
 * the page outside every box ends an edit; a scroll, a pinch or a long press
 * there does not, and what is under the layer gets every such touch. A finger
 * on another page isn't seen, so a pinch over two pages can end the edit. A
 * disabled box takes a tap as a press and opens no editor, menu or dialog,
 * and one that turns disabled closes the one it has open; the text typed
 * before is still written.
 * Each box takes a tap over at least 48 dp each way, short of its
 * neighbours and of the page's edge, and only there: Compose's own touch
 * target expansion is off inside the layer, so two boxes never compete for a
 * tap.
 *
 * While the model's mode is `SHOW` the layer draws its chrome and takes no
 * touches; in `DESIGN` it draws nothing, since the annotation layer draws
 * the widgets then. With [passesTouches] it takes no touches in any mode and
 * has no pointer input at all, so a gesture under it gets them.
 *
 * The layer fills its frame and maps the whole frame onto the page as the
 * stage shows it, so size it to the page and place it over the page's
 * image. It loads the page's widgets while it shows, and unloads them when
 * it leaves the composition or moves to another page, which commits any
 * text typed into them. It does not run [model]: run
 * [FormLayerModel.start] once for the document, so the layer follows the
 * form's mode, settings and cursor.
 *
 * @param model the document's form layer ([FormLayerModel]).
 * @param visiblePage the page as the stage reports it.
 * @param info the same page's [PageInfo], for its unrotated size.
 * @param drawnRevision the revision of the page image the stage presented,
 *   not of the one it asked for, from `StageReaderModel.presentedRevisions`
 *   (`0` for a page that is absent). A change says the page shows a new
 *   image; a text committed while that image was being drawn may not be in it.
 * @param passesTouches whether every touch passes through to what is under
 *   the layer.
 */
@Composable
public fun FormLayer(
    model: FormLayerModel,
    visiblePage: StageVisiblePage,
    info: PageInfo,
    drawnRevision: Long,
    passesTouches: Boolean,
    modifier: Modifier = Modifier,
) {
    val page = visiblePage.page
    val mode by model.mode.collectAsState()
    val settings by model.settings.collectAsState()
    val loaded by model.items(page).collectAsState()
    val drafts by model.drafts.collectAsState()
    val committed by model.committedTexts.collectAsState()
    val focusedWidget by model.focusedWidget.collectAsState()
    val scope = rememberCoroutineScope()
    val focusManager = LocalFocusManager.current
    val report = LocalFormLayerCalls.current
    val takesInput = mode == FormLayerMode.FILL && !passesTouches
    // The text box whose editor shows, and the list box whose dialog shows.
    var editing by remember(model, page) { mutableStateOf<FormWidgetKey?>(null) }
    var listing by remember(model, page) { mutableStateOf<FormWidgetKey?>(null) }

    KeyboardReader()
    LaunchedEffect(model, page) { model.load(page) }
    // The model holds every draft, so unloading the page commits the text of
    // an editor that is still open.
    DisposableEffect(model, page) { onDispose { model.unload(page) } }
    val lastDrawn = remember(model, page) { longArrayOf(drawnRevision) }
    SideEffect {
        if (lastDrawn[0] != drawnRevision) {
            lastDrawn[0] = drawnRevision
            model.pageRendered(page)
        }
    }

    /**
     * Writes the draft of the text box [key], if it has one, in any mode: a
     * tool picked mid-edit turns the mode to `SHOW` and closes the editor,
     * and the text typed before still lands.
     */
    fun commit(key: FormWidgetKey) {
        val item = model.items(page).value.firstOrNull { FormWidgetKey(it) == key } ?: return
        // Undispatched, so the model has started the write when this returns:
        // the blur reported next goes to the form after it. The model writes in
        // its own scope, so this one ending stops nothing. The commit clears
        // the draft first, so a second commit of the same box, from Next and
        // the lost focus, finds none.
        scope.launch(start = CoroutineStart.UNDISPATCHED) { model.commitDraft(item) }
    }

    // The cursor the layer acted on last: at first the one it finds when it
    // appears, which opens no editor. `null` again once the layer reports
    // that box's blur.
    val followed = remember(model, page) { arrayOf(FollowedCursor(focusedWidget, box = null)) }
    // Counts the blurs the layer reports. One and the form's next move into
    // the same box can both fall between two compositions: `focusedWidget`
    // then reads as it did before, and only this says that the editor closed.
    var blurs by remember(model, page) { mutableIntStateOf(0) }

    /**
     * The cursor left [item]'s box, or its editor can't open. Writes its text
     * and gives the cursor back. The model has taken both when this returns,
     * also while the layer leaves the composition.
     */
    fun giveBack(item: FormFillItem) {
        val key = FormWidgetKey(item)
        commit(key)
        if (editing == key) editing = null
        if (followed[0].widget == item.annotationRef) followed[0] = FollowedCursor(null, box = null)
        blurs++
        scope.launch(start = CoroutineStart.UNDISPATCHED) { model.controlBlurred(item) }
    }

    // Opens the editor of the text box the form put the cursor in, when it
    // is on this page, and closes this page's editor otherwise. When no box
    // has the cursor, only the editor of the box that had it closes: a tap
    // opens the next box's editor before the form moves the cursor there.
    LaunchedEffect(focusedWidget, blurs) {
        // Not the composed value, which can be older than the blur counted.
        val widget = model.focusedWidget.value
        val before = followed[0]
        if (widget == before.widget) return@LaunchedEffect
        val item = widget?.let { w -> model.items(page).value.firstOrNull { it.annotationRef == w } }
        followed[0] = FollowedCursor(widget, item?.let(::FormWidgetKey))
        val textBox = item?.takeIf { it.control is FormFillControlText && !it.disabled }
        val next = textBox?.takeIf { takesInput }?.let(::FormWidgetKey)
        val old = editing
        if (widget != null || old == before.box) {
            if (old != null && old != next) commit(old)
            editing = next
        }
        // No editor opens while input is off, so none takes the cursor or
        // loses it: the box gives it back here. The model doesn't know of
        // `passesTouches`.
        if (textBox != null && !takesInput) giveBack(textBox)
    }

    /** Whether the box [key] can have an editor or a dialog open: input is on, and the box is on the page and isn't disabled. */
    fun staysOpen(key: FormWidgetKey): Boolean = takesInput && loaded.any { !it.disabled && FormWidgetKey(it) == key }

    // Input turning off (`passesTouches`, or the mode leaving FILL) or the
    // box turning disabled or leaving the page ends the edit and closes a
    // list box's dialog, or it would open by itself once the box is back. An
    // editor with the focus has left the composition by now and reported its
    // blur; one that never took it gives the cursor back here.
    val editingEnds = editing?.let { !staysOpen(it) } == true
    LaunchedEffect(editingEnds) {
        val key = editing
        if (!editingEnds || key == null) return@LaunchedEffect
        editing = null
        model.items(page).value.firstOrNull { FormWidgetKey(it) == key }?.let(::giveBack)
    }
    val listingEnds = listing?.let { !staysOpen(it) } == true
    LaunchedEffect(listingEnds) { if (listingEnds) listing = null }

    val items = if (mode == FormLayerMode.DESIGN) emptyList() else loaded
    val textColor = cssColor(settings.color) ?: Color.Black
    val viewConfiguration = LocalViewConfiguration.current
    val noTouchExpansion = remember(viewConfiguration) { NoTouchTargetExpansion(viewConfiguration) }
    val touches = remember { LayerTouches() }
    // Only while an editor is open, so a layer with none has no pointer input
    // of its own and a press outside its boxes passes it by.
    val sharing = if (takesInput && editing != null) Modifier.sharesOutsideTouches(touches) else Modifier
    BoxWithConstraints(modifier.then(sharing)) {
        val density = LocalDensity.current.density
        val frame = LocalSize(
            if (constraints.hasBoundedWidth) constraints.maxWidth / density else 0f,
            if (constraints.hasBoundedHeight) constraints.maxHeight / density else 0f,
        )
        val placements = remember(items, visiblePage, info, frame) { items.map { formBoxPlacement(it, visiblePage, info, frame) } }
        val outsets = remember(placements, frame) { formHitOutsets(placements, frame) }
        // While an editor is open, a tap on the page outside every box ends
        // the edit; a scroll, a pinch or a long press does not. Under the
        // boxes, so only a touch none of them takes reaches it, and one for
        // each editor, so a touch older than the edit can't end it. An edit
        // that ends for another reason during a long press selection ends
        // that selection's drag.
        if (takesInput) {
            editing?.let { open ->
                key(open) { Spacer(Modifier.fillMaxSize().tapOutsideBoxes(touches) { focusManager.clearFocus() }) }
            }
        }
        CompositionLocalProvider(LocalViewConfiguration provides noTouchExpansion) {
            items.forEachIndexed { index, item ->
                val widget = FormWidgetKey(item)
                key(widget) {
                    FormBox(
                        item = item,
                        placement = placements[index],
                        outset = outsets[index],
                        chrome = formBoxChrome(item, settings, placements[index]),
                        shown = if (item.control is FormFillControlText) drafts[widget] ?: committed[widget] else null,
                        textColor = textColor,
                        takesInput = takesInput,
                        editing = editing == widget && staysOpen(widget),
                        listing = listing == widget && staysOpen(widget),
                        actions = BoxActions(
                            press = {
                                report(FormLayerCall.PRESS, item)
                                focusManager.clearFocus()
                                scope.launch { model.press(item) }
                            },
                            edit = {
                                report(FormLayerCall.FOCUS, item)
                                report(FormLayerCall.PRESS, item)
                                editing = widget
                                // The tap runs the widget's action too, as on the web.
                                scope.launch {
                                    model.focus(item)
                                    model.press(item)
                                }
                            },
                            openList = {
                                report(FormLayerCall.PRESS, item)
                                focusManager.clearFocus()
                                listing = widget
                                scope.launch { model.press(item) }
                            },
                            closeList = { if (listing == widget) listing = null },
                            select = { values -> scope.launch { model.select(values, item) } },
                            draft = { text -> model.setDraft(text, item) },
                            draftNow = { model.draft(item) },
                            // The form's next move starts from where the cursor is.
                            // Undispatched: an unload right after knows of it.
                            focused = { scope.launch(start = CoroutineStart.UNDISPATCHED) { model.controlFocused(item) } },
                            blurred = { giveBack(item) },
                            next = { backward ->
                                commit(widget)
                                scope.launch { model.focusNext(backward) }
                            },
                            done = { focusManager.clearFocus() },
                        ),
                    )
                }
            }
        }
    }
}

/** A value of the form's cursor the layer acted on: its [widget], and that widget's [box] when it is on the layer's page. */
private class FollowedCursor(val widget: AnnotationRef?, val box: FormWidgetKey?)

/** What a tap on a box asks of the model. */
internal enum class FormLayerCall { PRESS, FOCUS }

/** Hears each [FormLayerCall] a box makes, as it makes it. Only tests provide one. */
internal val LocalFormLayerCalls = staticCompositionLocalOf<(FormLayerCall, FormFillItem) -> Unit> { { _, _ -> } }

/** What a box's controls do, bound to its item by the layer. */
private class BoxActions(
    /** A tap on a box that presses: a toggle, a button, a signature or image box, a disabled box. */
    val press: () -> Unit,
    /** A tap on a text box: opens its editor. */
    val edit: () -> Unit,
    val openList: () -> Unit,
    val closeList: () -> Unit,
    val select: (List<String>) -> Unit,
    val draft: (String) -> Unit,
    /** The box's draft as the model holds it now. */
    val draftNow: () -> String?,
    /** The editor took the focus. */
    val focused: () -> Unit,
    /** The editor lost the focus. */
    val blurred: () -> Unit,
    /** Moves the cursor on, or back when `true`. */
    val next: (Boolean) -> Unit,
    val done: () -> Unit,
)

/** One widget's box: its chrome, and its control while the fields take input. */
@Composable
private fun FormBox(
    item: FormFillItem,
    placement: FormBoxPlacement,
    outset: LocalSize,
    chrome: FormFieldChrome,
    /** The text a text box holds that the page image may not show yet: its draft, else the text it committed. */
    shown: String?,
    textColor: Color,
    takesInput: Boolean,
    editing: Boolean,
    listing: Boolean,
    actions: BoxActions,
) {
    val control = item.control
    val text = control as? FormFillControlText
    val multiline = text?.multiline == true
    val padding = 2 * placement.scale
    val fontSize = with(LocalDensity.current) { chrome.placeholderSize.dp.toSp() }
    val style = TextStyle(color = textColor, fontSize = fontSize)
    var menu by remember { mutableStateOf(false) }
    // Input turning off, or the box turning disabled, closes the menu for good,
    // so it doesn't open by itself when input is back.
    val menuStays = takesInput && !item.disabled
    LaunchedEffect(menuStays) { if (!menuStays) menu = false }

    val described = Modifier.semantics {
        contentDescription = item.label
        when (control) {
            is FormFillControlToggle -> {
                role = if (control.radio) Role.RadioButton else Role.Checkbox
                toggleableState = ToggleableState(control.checked)
            }
            is FormFillControlText -> stateDescription = if (control.password) "" else shown ?: control.value
            is FormFillControlChoice -> stateDescription = chosenLabels(control.options, control.selected)
            else -> role = Role.Button
        }
    }
    val tapped = when {
        !takesInput -> Modifier
        // A tap beside the editor, still in the box's tap area, does nothing:
        // it is the box's, and ends no edit. The editor takes its own taps.
        editing -> Modifier.pointerInput(Unit) { detectTapGestures { } }
        item.disabled -> Modifier.clickable(interactionSource = null, indication = null, onClick = actions.press)
        control is FormFillControlText -> Modifier.clickable(interactionSource = null, indication = null, onClick = actions.edit)
        control is FormFillControlChoice && control.list -> Modifier.clickable(interactionSource = null, indication = null, onClick = actions.openList)
        control is FormFillControlChoice -> Modifier.clickable(interactionSource = null, indication = null) {
            actions.press()
            menu = true
        }
        else -> Modifier.clickable(interactionSource = null, indication = null, onClick = actions.press)
    }

    Box(
        Modifier
            .placedAt(placement, outset)
            .graphicsLayer { rotationZ = placement.angle.toFloat() }
            .then(if (editing) Modifier else described)
            .then(tapped),
    ) {
        Box(
            Modifier
                .offset(outset.width.dp, outset.height.dp)
                .size(placement.size.width.dp, placement.size.height.dp)
                .chrome(chrome, showsPlaceholder = shown == null && !editing, multiline = multiline, padding = padding),
        ) {
            when {
                editing && text != null -> TextEditor(item, text, shown, style, padding, actions)
                shown != null -> TextBox(shown, password = text?.password == true, multiline = multiline, style = style, padding = padding)
            }
            if (control is FormFillControlChoice && !control.list) {
                DropdownMenu(expanded = menu && menuStays, onDismissRequest = { menu = false }) {
                    for (option in control.options) {
                        val chosen = option.value in control.selected
                        DropdownMenuItem(
                            text = { Text(option.label) },
                            trailingIcon = if (chosen) ({ Text("✓") }) else null,
                            modifier = Modifier.semantics { selected = chosen },
                            onClick = {
                                menu = false
                                actions.select(listOf(option.value))
                            },
                        )
                    }
                }
            }
            if (listing && control is FormFillControlChoice) {
                ChoiceList(control, done = { values ->
                    actions.closeList()
                    actions.select(values)
                }, cancel = actions.closeList)
            }
        }
    }
}

/**
 * How long the keyboard stays away before its hiding ends an edit. It can
 * hide and show again for a moment when the cursor moves between editors.
 */
internal const val FORM_KEYBOARD_SETTLE_MS: Long = 250

/**
 * Reads whether the keyboard shows for as long as the layer is composed.
 * Compose stops following the window's insets when their last reader leaves,
 * but keeps the last ones it had. An editor that was the only reader could
 * then start from a keyboard that is long gone, and take the correction for
 * a hide. Its own composable, so the keyboard doesn't recompose the layer.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun KeyboardReader() {
    WindowInsets.isImeVisible
}

/** A text box's editor, framed to the box, opaque white, typing into the model's draft. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun TextEditor(
    item: FormFillItem,
    control: FormFillControlText,
    shown: String?,
    style: TextStyle,
    padding: Float,
    actions: BoxActions,
) {
    val requester = remember { FocusRequester() }
    // The model holds the text. This holds the cursor, and its change
    // recomposes the editor so it reads the draft the keystroke just set.
    var field by remember {
        val initial = shown ?: control.value
        mutableStateOf(TextFieldValue(initial, TextRange(initial.length)))
    }
    val value = field.copy(text = actions.draftNow() ?: shown ?: control.value)
    var focused by remember { mutableStateOf(false) }
    val previous = stringResource(R.string.embedpdf_form_previous)
    val next = stringResource(R.string.embedpdf_form_next)
    val done = stringResource(R.string.embedpdf_form_done)
    // The keyboard going away ends the edit: Back hides it but leaves the
    // focus, and a multiline box's keyboard has no Done. Only once it stays
    // away: a show restarts the effect, and the editor leaving the composition
    // cancels it, so a flicker ends nothing and the wait of an edit that ended
    // another way can't end the next one.
    val keyboardShows = WindowInsets.isImeVisible
    val keyboardShown = remember { BooleanArray(1) }
    LaunchedEffect(keyboardShows) {
        if (keyboardShows) {
            keyboardShown[0] = true
        } else if (keyboardShown[0] && focused) {
            delay(FORM_KEYBOARD_SETTLE_MS)
            // The focus as it is now: it may have gone during the wait.
            if (focused) {
                keyboardShown[0] = false
                actions.done()
            }
        }
    }
    BasicTextField(
        value = value,
        onValueChange = { typed ->
            val limit = control.maxLength?.toInt()
            val clamped = if (limit != null && typed.text.length > limit) typed.copy(text = typed.text.take(limit)) else typed
            if (clamped.text != value.text) actions.draft(clamped.text)
            field = clamped
        },
        textStyle = style,
        singleLine = !control.multiline,
        visualTransformation = if (control.password) PasswordVisualTransformation() else VisualTransformation.None,
        keyboardOptions = KeyboardOptions(
            keyboardType = if (control.password) KeyboardType.Password else KeyboardType.Text,
            imeAction = if (control.multiline) ImeAction.Default else ImeAction.Next,
        ),
        keyboardActions = KeyboardActions(
            onNext = { actions.next(false) },
            onPrevious = { actions.next(true) },
            onDone = { actions.done() },
        ),
        cursorBrush = SolidColor(style.color),
        modifier = Modifier
            .fillMaxSize()
            .background(Color.White)
            .focusRequester(requester)
            .onFocusChanged { state ->
                if (!focused && state.isFocused) actions.focused()
                if (focused && !state.isFocused) actions.blurred()
                focused = state.isFocused
            }
            .semantics {
                contentDescription = item.label
                customActions = listOf(
                    CustomAccessibilityAction(previous) { actions.next(true); true },
                    CustomAccessibilityAction(next) { actions.next(false); true },
                    CustomAccessibilityAction(done) { actions.done(); true },
                )
            },
        decorationBox = { inner ->
            Box(
                Modifier.fillMaxSize().padding(horizontal = padding.dp, vertical = if (control.multiline) padding.dp else 0.dp),
                contentAlignment = if (control.multiline) Alignment.TopStart else Alignment.CenterStart,
            ) { inner() }
        },
    )
    // Once the editor is in the composition, so the focus finds it.
    LaunchedEffect(Unit) { requester.requestFocus() }
}

/** [text] as the box shows it until the page image does: opaque, read-only. */
@Composable
private fun TextBox(text: String, password: Boolean, multiline: Boolean, style: TextStyle, padding: Float) {
    Box(
        Modifier
            .fillMaxSize()
            .background(Color.White)
            .clipToBounds()
            .padding(horizontal = padding.dp, vertical = if (multiline) padding.dp else 0.dp),
        contentAlignment = if (multiline) Alignment.TopStart else Alignment.CenterStart,
    ) {
        BasicText(
            if (password) "•".repeat(text.length) else text,
            style = style,
            maxLines = if (multiline) Int.MAX_VALUE else 1,
            softWrap = multiline,
            overflow = TextOverflow.Clip,
        )
    }
}

/** A list box's options in a dialog, one chosen at a time or several, written on Done. */
@Composable
private fun ChoiceList(control: FormFillControlChoice, done: (List<String>) -> Unit, cancel: () -> Unit) {
    var chosen by remember { mutableStateOf(control.selected.toSet()) }
    Dialog(onDismissRequest = cancel) {
        Surface(shape = MaterialTheme.shapes.large, tonalElevation = 6.dp) {
            Column(Modifier.widthIn(min = 220.dp).padding(vertical = 8.dp)) {
                Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())) {
                    for (option in control.options) {
                        val on = option.value in chosen
                        val pick = {
                            chosen = when {
                                !control.multi -> setOf(option.value)
                                on -> chosen - option.value
                                else -> chosen + option.value
                            }
                        }
                        val row = if (control.multi) {
                            Modifier.toggleable(value = on, role = Role.Checkbox, onValueChange = { pick() })
                        } else {
                            Modifier.selectable(selected = on, role = Role.RadioButton, onClick = pick)
                        }
                        Row(
                            row.fillMaxWidth().heightIn(min = 48.dp).padding(horizontal = 16.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            if (control.multi) Checkbox(checked = on, onCheckedChange = null) else RadioButton(selected = on, onClick = null)
                            Text(option.label)
                        }
                    }
                }
                Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp), horizontalArrangement = Arrangement.End) {
                    TextButton(onClick = cancel) { Text(stringResource(R.string.embedpdf_cancel)) }
                    TextButton(onClick = { done(control.options.map { it.value }.filter { it in chosen }) }) {
                        Text(stringResource(R.string.embedpdf_form_done))
                    }
                }
            }
        }
    }
}

/**
 * Draws [chrome] behind the box: its fill, its edge inside it, and its
 * placeholder while [showsPlaceholder].
 */
@Composable
private fun Modifier.chrome(chrome: FormFieldChrome, showsPlaceholder: Boolean, multiline: Boolean, padding: Float): Modifier {
    val measurer = rememberTextMeasurer()
    val fontSize = with(LocalDensity.current) { chrome.placeholderSize.dp.toSp() }
    return drawWithCache {
        val words = chrome.placeholder?.takeIf { showsPlaceholder }
        val inset = padding * density
        val insetY = if (multiline) inset else 0f
        val innerWidth = max(0f, size.width - 2 * inset)
        val layout = words?.let {
            measurer.measure(
                it,
                TextStyle(color = chrome.placeholderColor ?: Color.Gray, fontSize = fontSize),
                maxLines = if (multiline) Int.MAX_VALUE else 1,
                softWrap = multiline,
                overflow = TextOverflow.Clip,
                constraints = Constraints(maxWidth = innerWidth.roundToInt()),
            )
        }
        onDrawBehind {
            chrome.fill?.let { drawRect(it) }
            val edge = chrome.edge
            if (edge != null && chrome.edgeWidth > 0) {
                val width = chrome.edgeWidth * density
                drawRect(edge, Offset(width / 2, width / 2), LocalSize(size.width - width, size.height - width), style = Stroke(width))
            }
            if (layout != null) {
                val textWidth = layout.size.width.toFloat()
                val x = when (chrome.placeholderAlign) {
                    FormPlaceholderAlign.LEFT -> inset
                    FormPlaceholderAlign.CENTER -> inset + (innerWidth - textWidth) / 2
                    FormPlaceholderAlign.RIGHT -> size.width - inset - textWidth
                }
                val y = if (multiline) insetY else (size.height - layout.size.height) / 2
                clipRect { drawText(layout, topLeft = Offset(x, y)) }
            }
        }
    }
}

/** What the layer knows of its touches while an editor is open, shared by its root and its area outside the boxes. */
private class LayerTouches {
    /** Whether the hit test under way found the area outside the boxes. */
    var landedOutside = false

    /** The most fingers the touch has had on the layer at once, the boxes included. */
    var fingers = 0
}

/**
 * Lets what is under the layer have the touches that land outside the boxes,
 * and counts the layer's fingers in [touches]. Goes on the layer's root:
 * Compose asks only a node's own modifiers whether it shares a touch with
 * its siblings, never its children's.
 */
private fun Modifier.sharesOutsideTouches(touches: LayerTouches): Modifier = this then SharesOutsideElement(touches)

private data class SharesOutsideElement(val touches: LayerTouches) : ModifierNodeElement<SharesOutsideNode>() {
    override fun create() = SharesOutsideNode(touches)
    override fun update(node: SharesOutsideNode) {
        node.touches = touches
    }
}

private class SharesOutsideNode(var touches: LayerTouches) : Modifier.Node(), PointerInputModifierNode {
    // A hit test asks the children it hits before their parent, so the answer
    // of the area outside the boxes is in. A touch on a box leaves it false.
    // Compose doesn't document that order. FormLayerTest pins it:
    // aPressOutsideTheBoxesReachesTheLayerUnderIt and
    // aPressOnABoxDoesNotReachTheLayerUnderIt.
    override fun sharePointerInputWithSiblings(): Boolean = touches.landedOutside.also { touches.landedOutside = false }

    // The initial pass comes here before it goes to the children.
    override fun onPointerEvent(pointerEvent: PointerEvent, pass: PointerEventPass, bounds: IntSize) {
        if (pass != PointerEventPass.Initial) return
        val changes = pointerEvent.changes
        if (changes.none { it.previousPressed }) touches.fingers = 0
        touches.fingers = max(touches.fingers, changes.count { it.pressed || it.previousPressed })
    }

    override fun onCancelPointerInput() {
        touches.fingers = 0
    }
}

/**
 * Calls [tapped] when a tap ends on this node, the area outside the boxes: a
 * touch of one finger that stays within the touch slop and is shorter than a
 * long press. It consumes nothing and shares the touch, so a layer under
 * this one and a stage whose gestures sit around it, as [StageReader]'s do,
 * still get it. Needs [sharesOutsideTouches] with the same [touches] on the
 * layer's root.
 */
private fun Modifier.tapOutsideBoxes(touches: LayerTouches, tapped: () -> Unit): Modifier = this then TapOutsideElement(touches, tapped)

private data class TapOutsideElement(val touches: LayerTouches, val tapped: () -> Unit) : ModifierNodeElement<TapOutsideNode>() {
    override fun create() = TapOutsideNode(touches, tapped)
    override fun update(node: TapOutsideNode) {
        node.touches = touches
        node.tapped = tapped
    }
}

private class TapOutsideNode(var touches: LayerTouches, var tapped: () -> Unit) :
    Modifier.Node(),
    PointerInputModifierNode,
    CompositionLocalConsumerModifierNode {
    private class Press(val at: Offset, val uptimeMillis: Long)

    /** The touch under way, while it can still be a tap. */
    private var press: Press? = null

    override fun sharePointerInputWithSiblings(): Boolean {
        touches.landedOutside = true
        return true
    }

    override fun onPointerEvent(pointerEvent: PointerEvent, pass: PointerEventPass, bounds: IntSize) {
        if (pass != PointerEventPass.Initial) return
        if (touches.fingers > 1) {
            press = null
            return
        }
        val change = pointerEvent.changes.firstOrNull() ?: return
        // From the root, since the page can move under the finger.
        val at = requireLayoutCoordinates().localToRoot(change.position)
        if (change.changedToDownIgnoreConsumed()) {
            press = Press(at, change.uptimeMillis)
            return
        }
        val start = press ?: return
        val configuration = currentValueOf(LocalViewConfiguration)
        val stayed = (at - start.at).getDistance() <= configuration.touchSlop
        val short = change.uptimeMillis - start.uptimeMillis < configuration.longPressTimeoutMillis
        if (!stayed || !short) press = null
        if (change.changedToUpIgnoreConsumed()) {
            press = null
            if (stayed && short) tapped()
        }
    }

    override fun onCancelPointerInput() {
        press = null
    }
}

/**
 * Places the box's tap area, [placement]'s unturned box grown by [outset]
 * on each side, centred on the box's middle in the layer.
 */
private fun Modifier.placedAt(placement: FormBoxPlacement, outset: LocalSize): Modifier = layout { measurable, _ ->
    val width = ((placement.size.width + 2 * outset.width) * density).roundToInt().coerceAtLeast(0)
    val height = ((placement.size.height + 2 * outset.height) * density).roundToInt().coerceAtLeast(0)
    val placeable = measurable.measure(Constraints.fixed(width, height))
    layout(width, height) {
        placeable.place(
            (placement.center.x * density - width / 2f).roundToInt(),
            (placement.center.y * density - height / 2f).roundToInt(),
        )
    }
}

/** The labels of a choice box's chosen values; a value no option names, which an editable dropdown can hold, reads as itself. */
private fun chosenLabels(options: List<FormChoiceOption>, selected: List<String>): String =
    selected.joinToString(", ") { value -> options.firstOrNull { it.value == value }?.label ?: value }

/**
 * [base] with no minimum touch target: inside the layer each box's tap
 * area is its own ([formHitOutsets]), and Compose's expansion of a small
 * pointer target would reach past it, over a neighbour's area or the stage.
 */
private class NoTouchTargetExpansion(private val base: ViewConfiguration) : ViewConfiguration by base {
    override val minimumTouchTargetSize: DpSize get() = DpSize.Zero
}

/**
 * Where a widget's box sits in the layer, in dp.
 *
 * @property angle the box's clockwise turn in degrees: the widget's own and the page's.
 * @property center the middle of the box, from the layer's top left.
 * @property scale dp per page point.
 * @property size the box before its turn: the widget's `frame` in dp.
 */
internal data class FormBoxPlacement(
    val angle: Double,
    val center: Offset,
    val scale: Float,
    val size: LocalSize,
) {
    /** The layer's upright rectangle around the turned box. */
    val uprightBounds: LocalRect
        get() {
            val (across, along) = turn
            val width = size.width * across + size.height * along
            val height = size.width * along + size.height * across
            return LocalRect(center.x - width / 2, center.y - height / 2, center.x + width / 2, center.y + height / 2)
        }

    /** How far the upright rectangle grows per dp the unturned box grows on every side: 1 at a quarter turn, up to √2 at an eighth. */
    val growth: Float get() = turn.first + turn.second

    /** The magnitudes of the turn's cosine and sine. */
    private val turn: Pair<Float, Float>
        get() {
            val radians = Math.toRadians(angle)
            return abs(cos(radians)).toFloat() to abs(sin(radians)).toFloat()
        }
}

/**
 * The smallest tap area a box gets, in dp: the 48 dp minimum of Android's
 * accessibility guidance. On iOS a 13-point checkbox at the scale a phone
 * fits the page to never got a tap at its centre.
 */
internal const val FORM_MINIMUM_HIT_SIZE: Float = 48f

/**
 * How far each box's tap area reaches past its unturned sides, `width` past
 * the left and right and `height` past the top and bottom, so the area is at
 * least [minimum] each way. A box never reaches more than half the gap to its
 * nearest neighbour, so two tap areas never overlap: two radios 6 dp apart
 * reach 3 dp each.
 *
 * Boxes that touch or overlap get no outset: a tap at the middle of a
 * 12.8-point box still lands
 * (`abuttingBoxesAtAFittedScaleTakeATapAtTheirMiddle`).
 * The area also stops at the page's edge, so it never reaches over the next
 * page. [frame] is the layer's size in dp, which covers the page as shown. A
 * box that touches the edge or reaches past it gets no outset. A side of
 * [frame] that is 0 is one the layer has no bound for, and holds no box back.
 *
 * Performance: every pair of boxes is measured, each time the page's widgets
 * or the layer's size change; a page with hundreds of widgets would want a
 * grid instead.
 */
internal fun formHitOutsets(
    placements: List<FormBoxPlacement>,
    frame: LocalSize,
    minimum: Float = FORM_MINIMUM_HIT_SIZE,
): List<LocalSize> {
    val bounds = placements.map { it.uprightBounds }
    return placements.mapIndexed { index, placement ->
        val box = bounds[index]
        // To the nearest page edge; zero or less when the box touches it or
        // reaches past. A side without a bound has no edge.
        var edge = Float.POSITIVE_INFINITY
        if (frame.width > 0) edge = min(edge, min(box.left, frame.width - box.right))
        if (frame.height > 0) edge = min(edge, min(box.top, frame.height - box.bottom))
        var room = max(0f, edge) / placement.growth
        for (other in bounds.indices) {
            if (other == index) continue
            // The gap along the axis that separates the two; zero when they
            // touch or overlap.
            val dx = max(bounds[other].left - bounds[index].right, bounds[index].left - bounds[other].right)
            val dy = max(bounds[other].top - bounds[index].bottom, bounds[index].top - bounds[other].bottom)
            room = min(room, max(0f, max(dx, dy)) / 2 / placement.growth)
        }
        LocalSize(
            min(room, max(0f, (minimum - placement.size.width) / 2)),
            min(room, max(0f, (minimum - placement.size.height) / 2)),
        )
    }
}

/** [item]'s chrome at [placement], capped by the unturned box's height. */
internal fun formBoxChrome(item: FormFillItem, settings: FormFieldSettings, placement: FormBoxPlacement): FormFieldChrome =
    formFieldChromeOf(item, settings, boxHeight = placement.size.height, viewScale = placement.scale)

/**
 * Where [item]'s box sits on [visiblePage], shown in a layer of [frame] dp.
 * The control is laid out in the widget's unturned `frame` and turned about
 * the middle of its `bounds` by its rotation and the page's, so text runs
 * along the field as the page paints it.
 */
internal fun formBoxPlacement(item: FormFillItem, visiblePage: StageVisiblePage, info: PageInfo, frame: LocalSize): FormBoxPlacement {
    val geometry = visiblePage.geometry(info)
    // A unit square is one scale wide and tall at any quarter turn.
    val scale = localRect(PageRect(0.0, 0.0, 1.0, 1.0), frame, geometry).width
    val bounds = localRect(item.bounds, frame, geometry)
    return FormBoxPlacement(
        angle = (item.rotation + visiblePage.transform.rotation) % 360,
        center = bounds.center,
        scale = scale,
        size = LocalSize((item.frame.width * scale).toFloat(), (item.frame.height * scale).toFloat()),
    )
}
