package io.github.manuelcoimbra.coimanide;

import android.app.NativeActivity;
import android.content.Intent;
import android.os.Bundle;
import android.os.Process;
import android.view.HapticFeedbackConstants;
import android.view.ViewGroup;

/**
 * Coiman's window: the native one, with a view of one pixel that the keyboard types into, and what
 * Android only tells an activity (files from other apps, answers to what was asked).
 *
 * <p>The public methods are called by Coiman, on its own thread.
 */
public final class CoimanActivity extends NativeActivity {
    private TypingView typing;
    private Outside outside;

    static {
        System.loadLibrary("coiman_android");
    }

    @Override
    protected void onCreate(Bundle state) {
        outside = new Outside(this);
        super.onCreate(state);
        typing = new TypingView(this);
        addContentView(typing, new ViewGroup.LayoutParams(1, 1));
        // Made anew by Android, it has the intent it had before.
        if (state == null) {
            outside.take(getIntent());
        }
    }

    @Override
    public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (focused && typing != null) {
            typing.settle();
        }
    }

    /**
     * The window was closed: swiped away from the recent apps, or Quit. The process ends with it, as
     * a program does on a computer. Coiman can't open a second window in a process that had one,
     * and `super.onDestroy` would wait for it forever. Everything was saved when Coiman went out of
     * sight.
     */
    @Override
    protected void onDestroy() {
        JobsService.end(this);
        Process.killProcess(Process.myPid());
        super.onDestroy();
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        outside.take(intent);
    }

    @Override
    protected void onActivityResult(int request, int result, Intent answer) {
        super.onActivityResult(request, result, answer);
        if (request == Outside.CHOOSE && result == RESULT_OK) {
            outside.chosen(answer);
        }
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] names, int[] answers) {
        super.onRequestPermissionsResult(request, names, answers);
        if (request == Outside.ALLOW) {
            outside.answered();
        }
    }

    /**
     * What takes text now.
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

    /** Shows the system's file chooser. */
    public void chooseOutside() {
        runOnUiThread(outside::choose);
    }

    /** Asks for access to the device's storage. */
    public void allowStorage() {
        runOnUiThread(outside::allow);
    }

    /** See {@link Outside#storage}. */
    public String[] storage() {
        return outside.storage();
    }

    /** The recent projects, the last first. */
    public void recent(String[] paths) {
        runOnUiThread(() -> outside.recent(paths));
    }

    /** A key was pressed: a short vibration, where the system's settings have that on. */
    public void tick() {
        runOnUiThread(() -> getWindow().getDecorView().performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP));
    }

    /** A file was saved: one that came from another app is given back. */
    public void saved(String path) {
        outside.saved(path);
    }
}
