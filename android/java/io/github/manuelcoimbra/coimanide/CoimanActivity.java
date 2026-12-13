package io.github.manuelcoimbra.coimanide;

import android.app.NativeActivity;
import android.os.Bundle;
import android.view.ViewGroup;

/** Coiman's window: the native one, with a view of one pixel that the keyboard types into. */
public final class CoimanActivity extends NativeActivity {
    private TypingView typing;

    static {
        System.loadLibrary("coiman_android");
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        typing = new TypingView(this);
        addContentView(typing, new ViewGroup.LayoutParams(1, 1));
    }

    /**
     * Called by Coiman, on its own thread: what takes text now.
     *
     * @param field which field, to begin anew in another; 0 when none takes text
     * @param kind  see {@link TypingView}
     * @param text  the line around the cursor, where Coiman knows it, else null
     * @param cursor where the cursor is in it
     * @param seen  how many of the keyboard's changes Coiman had taken in by then
     * @param again call the keyboard up though it was called before: it was put away by hand
     */
    public void type(long field, int kind, String text, int cursor, int seen, boolean again) {
        runOnUiThread(() -> {
            if (typing != null) {
                typing.take(field, kind, text, cursor, seen, again);
            }
        });
    }
}
