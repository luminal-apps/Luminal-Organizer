package io.github.luminal_apps.organizer;

import android.app.AlertDialog;
import android.app.NativeActivity;
import android.content.DialogInterface;
import android.graphics.Color;
import android.graphics.Insets;
import android.os.Build;
import android.os.Bundle;
import android.text.InputFilter;
import android.text.InputType;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import android.widget.FrameLayout;

/** The window the Rust code draws in, plus the few things only Java can do. */
public final class MainActivity extends NativeActivity {
    static {
        // NativeActivity opens the library itself; this makes the native methods below findable.
        System.loadLibrary("organizer");
    }

    /** The entered text, or null when cancelled. */
    private static native void onText(String text);

    /** The parts of the window under system bars and cut-outs, in pixels. */
    private static native void onInsets(int left, int top, int right, int bottom);

    private AlertDialog dialog;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        Window window = getWindow();
        window.addFlags(WindowManager.LayoutParams.FLAG_DRAWS_SYSTEM_BAR_BACKGROUNDS);
        window.setStatusBarColor(Color.TRANSPARENT);
        window.setNavigationBarColor(Color.TRANSPARENT);
        View decor = window.getDecorView();
        if (Build.VERSION.SDK_INT >= 30) {
            window.setDecorFitsSystemWindows(false);
        } else {
            decor.setSystemUiVisibility(View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                    | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
        }
        if (Build.VERSION.SDK_INT >= 29) {
            window.setNavigationBarContrastEnforced(false);
        }
        decor.setOnApplyWindowInsetsListener((view, insets) -> {
            if (Build.VERSION.SDK_INT >= 30) {
                Insets i = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
                onInsets(i.left, i.top, i.right, i.bottom);
            } else {
                onInsets(insets.getStableInsetLeft(), insets.getStableInsetTop(),
                        insets.getStableInsetRight(), insets.getStableInsetBottom());
            }
            return view.onApplyWindowInsets(insets);
        });
        decor.requestApplyInsets();
    }

    /** Back leaves the app like Home does; the next launch continues where this one was. */
    @Override
    public void onBackPressed() {
        leave();
    }

    /** Called from Rust, which gets the Back key first. */
    void leave() {
        runOnUiThread(() -> moveTaskToBack(true));
    }

    @Override
    protected void onDestroy() {
        if (dialog != null) {
            dialog.dismiss();
        }
        super.onDestroy();
    }

    /** Called from Rust: dark icons in the system bars for the light themes. */
    void setLightBars(boolean light) {
        runOnUiThread(() -> {
            View decor = getWindow().getDecorView();
            if (Build.VERSION.SDK_INT >= 30) {
                int mask = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
                        | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
                WindowInsetsController controller = getWindow().getInsetsController();
                if (controller != null) {
                    controller.setSystemBarsAppearance(light ? mask : 0, mask);
                }
            } else {
                int mask = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
                int flags = decor.getSystemUiVisibility();
                decor.setSystemUiVisibility(light ? flags | mask : flags & ~mask);
            }
        });
    }

    /** Called from Rust: a native text box, so every keyboard and language works. */
    void askText(String title, String initial, String ok, String cancel) {
        runOnUiThread(() -> {
            if (isFinishing() || (dialog != null && dialog.isShowing())) {
                return;
            }
            EditText edit = new EditText(this);
            edit.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
                    | InputType.TYPE_TEXT_FLAG_AUTO_CORRECT);
            edit.setImeOptions(EditorInfo.IME_ACTION_DONE);
            edit.setFilters(new InputFilter[] {new InputFilter.LengthFilter(500)});
            edit.setText(initial);
            edit.setSelection(edit.length());
            FrameLayout box = new FrameLayout(this);
            int pad = Math.round(20 * getResources().getDisplayMetrics().density);
            box.setPadding(pad, pad / 2, pad, 0);
            box.addView(edit);

            boolean[] answered = {false};
            dialog = new AlertDialog.Builder(this)
                    .setTitle(title)
                    .setView(box)
                    .setPositiveButton(ok, (d, which) -> {
                        answered[0] = true;
                        onText(edit.getText().toString());
                    })
                    .setNegativeButton(cancel, null)
                    .setOnDismissListener(d -> {
                        if (!answered[0]) {
                            onText(null);
                        }
                    })
                    .create();
            edit.setOnEditorActionListener((view, action, event) -> {
                dialog.getButton(DialogInterface.BUTTON_POSITIVE).performClick();
                return true;
            });
            dialog.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE);
            dialog.show();
            edit.requestFocus();
        });
    }
}
