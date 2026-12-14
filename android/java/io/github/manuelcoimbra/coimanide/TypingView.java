package io.github.manuelcoimbra.coimanide;

import android.content.Context;
import android.text.Editable;
import android.text.InputType;
import android.text.Selection;
import android.text.SpannableStringBuilder;
import android.view.KeyEvent;
import android.view.View;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;

/**
 * What the keyboard types into: a copy of the line around Coiman's cursor. Each change the keyboard
 * makes to the copy (a word finished from a suggestion, a swipe, an accent) is told to Coiman as
 * the typing that leads to it, and Coiman's own changes are put in the copy.
 */
final class TypingView extends View {
    /** Code: no suggestions, which would "correct" names. */
    private static final int CODE = 0;
    /** Prose: suggestions and corrections. */
    private static final int PROSE = 1;
    /** A terminal: letters as they are typed. */
    private static final int TERMINAL = 2;

    private final InputMethodManager keyboard;
    private final Editable copy = new SpannableStringBuilder();
    private long field;
    private int kind;
    /** The copy as Coiman knows it. */
    private String told = "";
    private int toldCursor;
    /** Changes told to Coiman so far. */
    private int changes;
    private int batch;

    TypingView(Context context) {
        super(context);
        keyboard = (InputMethodManager) context.getSystemService(Context.INPUT_METHOD_SERVICE);
        setFocusable(true);
        setFocusableInTouchMode(true);
    }

    /**
     * Typing, for Coiman: from its cursor go {@code to} characters on (back, when negative), delete
     * the {@code delete} before it, type {@code text}, and go {@code then} characters on.
     */
    private static native void typed(int change, int to, int delete, String text, int then);

    void take(long newField, int newKind, String text, int cursor, int seen, boolean again) {
        if (newField == 0) {
            if (field != 0) {
                field = 0;
                keyboard.hideSoftInputFromWindow(getWindowToken(), 0);
                // One still on its way up doesn't hear that: once more, when it is there.
                postDelayed(() -> {
                    if (field == 0) {
                        keyboard.hideSoftInputFromWindow(getWindowToken(), 0);
                    }
                }, 700);
            }
            return;
        }
        boolean begin = newField != field || newKind != kind;
        boolean call = field == 0 || again;
        field = newField;
        kind = newKind;
        // A change on its way to Coiman: what it says is from before that.
        boolean late = seen != changes;
        if (begin || (!late && text != null && !(text.equals(told) && cursor == toldCursor))) {
            boolean sameText = !begin && text != null && text.equals(told);
            String line = text == null ? "" : text;
            if (!sameText) {
                copy.replace(0, copy.length(), line);
                BaseInputConnection.removeComposingSpans(copy);
            }
            Selection.setSelection(copy, Math.max(0, Math.min(cursor, copy.length())));
            told = copy.toString();
            toldCursor = Selection.getSelectionEnd(copy);
            if (sameText) {
                tellSelection();
            } else {
                keyboard.restartInput(this);
            }
        }
        if (call) {
            requestFocus();
            keyboard.showSoftInput(this, 0);
        }
    }

    /** A keyboard Android brought back by itself, with nothing to type into, goes. */
    void settle() {
        postDelayed(() -> {
            if (field == 0) {
                keyboard.hideSoftInputFromWindow(getWindowToken(), 0);
            }
        }, 700);
    }

    private void tellSelection() {
        keyboard.updateSelection(this, Selection.getSelectionStart(copy), Selection.getSelectionEnd(copy),
                BaseInputConnection.getComposingSpanStart(copy), BaseInputConnection.getComposingSpanEnd(copy));
    }

    /** After the keyboard changed the copy: the difference, told to Coiman. */
    private void changed() {
        if (batch > 0) {
            return;
        }
        String now = copy.toString();
        int cursor = Math.max(0, Selection.getSelectionEnd(copy));
        if (!now.equals(told) || cursor != toldCursor) {
            int start = 0;
            int shorter = Math.min(now.length(), told.length());
            while (start < shorter && now.charAt(start) == told.charAt(start)) {
                start++;
            }
            int end = 0;
            while (end < shorter - start
                    && now.charAt(now.length() - 1 - end) == told.charAt(told.length() - 1 - end)) {
                end++;
            }
            // Never half a character of two units (an emoji).
            if (start > 0 && Character.isHighSurrogate(now.charAt(start - 1))) {
                start--;
            }
            if (end > 0 && Character.isLowSurrogate(now.charAt(now.length() - end))) {
                end--;
            }
            int from = now.equals(told) ? toldCursor : told.length() - end;
            int typedTo = now.equals(told) ? toldCursor : now.length() - end;
            int deleted = now.equals(told) ? 0 : told.codePointCount(start, from);
            String text = now.equals(told) ? "" : now.substring(start, typedTo);
            int to = steps(told, toldCursor, from);
            int then = steps(now, typedTo, cursor);
            told = now;
            toldCursor = cursor;
            changes++;
            typed(changes, to, deleted, text, then);
        }
        tellSelection();
    }

    private static int steps(String text, int from, int to) {
        return from <= to ? text.codePointCount(from, to) : -text.codePointCount(to, from);
    }

    @Override
    public boolean onCheckIsTextEditor() {
        return true;
    }

    @Override
    public InputConnection onCreateInputConnection(EditorInfo info) {
        info.inputType = InputType.TYPE_CLASS_TEXT;
        if (kind == PROSE) {
            info.inputType |= InputType.TYPE_TEXT_FLAG_AUTO_CORRECT | InputType.TYPE_TEXT_FLAG_MULTI_LINE;
        } else if (kind == TERMINAL) {
            info.inputType |= InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS;
        } else {
            info.inputType |= InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS | InputType.TYPE_TEXT_FLAG_MULTI_LINE;
        }
        info.imeOptions = EditorInfo.IME_ACTION_NONE | EditorInfo.IME_FLAG_NO_EXTRACT_UI
                | EditorInfo.IME_FLAG_NO_FULLSCREEN | EditorInfo.IME_FLAG_NO_ENTER_ACTION;
        info.initialSelStart = Math.max(0, Selection.getSelectionStart(copy));
        info.initialSelEnd = Math.max(0, Selection.getSelectionEnd(copy));
        batch = 0;
        return new Typing();
    }

    private final class Typing extends BaseInputConnection {
        Typing() {
            super(TypingView.this, true);
        }

        @Override
        public Editable getEditable() {
            return copy;
        }

        @Override
        public boolean beginBatchEdit() {
            batch++;
            return true;
        }

        @Override
        public boolean endBatchEdit() {
            if (batch > 0) {
                batch--;
            }
            changed();
            return batch > 0;
        }

        @Override
        public boolean commitText(CharSequence text, int cursor) {
            boolean done = super.commitText(text, cursor);
            changed();
            return done;
        }

        @Override
        public boolean setComposingText(CharSequence text, int cursor) {
            boolean done = super.setComposingText(text, cursor);
            changed();
            return done;
        }

        @Override
        public boolean setSelection(int start, int end) {
            boolean done = super.setSelection(start, end);
            changed();
            return done;
        }

        @Override
        public boolean deleteSurroundingText(int before, int after) {
            // Nothing here to delete, but there may be in Coiman (the line above, a terminal).
            if (Selection.getSelectionEnd(copy) <= 0 && before > 0 && after == 0) {
                return press(KeyEvent.KEYCODE_DEL);
            }
            boolean done = super.deleteSurroundingText(before, after);
            changed();
            return done;
        }

        @Override
        public boolean performEditorAction(int action) {
            return press(KeyEvent.KEYCODE_ENTER);
        }

        private boolean press(int key) {
            return sendKeyEvent(new KeyEvent(KeyEvent.ACTION_DOWN, key))
                    && sendKeyEvent(new KeyEvent(KeyEvent.ACTION_UP, key));
        }
    }
}
