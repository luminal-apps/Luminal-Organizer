package io.github.luminal_apps.organizer;

import android.app.Dialog;
import android.app.NativeActivity;
import android.graphics.Color;
import android.graphics.Insets;
import android.graphics.Typeface;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.StateListDrawable;
import android.os.Build;
import android.os.Bundle;
import android.text.InputFilter;
import android.text.InputType;
import android.util.TypedValue;
import android.view.ContextThemeWrapper;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;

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

    private Dialog dialog;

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

    /**
     * Called from Rust: a text box drawn like the app's own dialogs (`App::dialog`) around a native
     * text field, so every keyboard and language works.
     *
     * @param colors panel, sunken, edge, pressed, text, main button
     */
    void askText(String title, String initial, String ok, String cancel, int[] colors) {
        runOnUiThread(() -> {
            if (isFinishing() || (dialog != null && dialog.isShowing())) {
                return;
            }
            int panel = colors[0], sunken = colors[1], edge = colors[2];
            int pressed = colors[3], ink = colors[4], main = colors[5];
            Typeface regular = Typeface.createFromAsset(getAssets(), "Inter-Regular.ttf");
            Typeface medium = Typeface.createFromAsset(getAssets(), "Inter-Medium.ttf");

            TextView heading = label(title, 16, medium, ink);
            heading.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
            heading.setPadding(dp(15), dp(10), dp(15), 0);

            EditText edit = new EditText(new ContextThemeWrapper(this, R.style.Dialog)) {
                /** One Back closes the box, where Android would only hide the keyboard at first. */
                @Override
                public boolean onKeyPreIme(int code, KeyEvent event) {
                    if (code != KeyEvent.KEYCODE_BACK) {
                        return super.onKeyPreIme(code, event);
                    }
                    if (event.getAction() == KeyEvent.ACTION_UP && !event.isCanceled()) {
                        dialog.dismiss();
                    }
                    return true;
                }
            };
            edit.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
                    | InputType.TYPE_TEXT_FLAG_AUTO_CORRECT);
            edit.setImeOptions(EditorInfo.IME_ACTION_DONE | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
            edit.setFilters(new InputFilter[] {new InputFilter.LengthFilter(500)});
            edit.setTypeface(regular);
            edit.setTextSize(TypedValue.COMPLEX_UNIT_DIP, 16);
            edit.setTextColor(ink);
            edit.setBackground(box(sunken, edge));
            edit.setPadding(dp(10), 0, dp(10), 0);
            if (Build.VERSION.SDK_INT >= 29) {
                GradientDrawable cursor = new GradientDrawable();
                cursor.setColor(ink);
                cursor.setSize(dp(2), 0);
                edit.setTextCursorDrawable(cursor);
            }
            edit.setText(initial);
            edit.setSelection(edit.length());

            TextView no = button(cancel, regular, ink, box(panel, edge), box(pressed, edge));
            TextView yes = button(ok, regular, Color.WHITE, box(main, main), box(pressed, main));
            LinearLayout buttons = new LinearLayout(this);
            buttons.setGravity(Gravity.END);
            LinearLayout.LayoutParams size = new LinearLayout.LayoutParams(dp(104), dp(40));
            size.setMarginStart(dp(8));
            buttons.addView(no, size);
            buttons.addView(yes, size);

            LinearLayout content = new LinearLayout(this);
            content.setOrientation(LinearLayout.VERTICAL);
            content.setBackground(box(panel, edge));
            content.setPadding(dp(1), dp(1), dp(1), dp(1));
            content.addView(heading, new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(40)));
            LinearLayout.LayoutParams field = new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(44));
            field.setMargins(dp(15), dp(12), dp(15), dp(16));
            content.addView(edit, field);
            LinearLayout.LayoutParams row = new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(40));
            row.setMargins(dp(15), 0, dp(15), dp(14));
            content.addView(buttons, row);

            boolean[] accepted = {false};
            Dialog box = new Dialog(this, R.style.Dialog);
            dialog = box;
            box.setContentView(content);
            // A stray tap must not throw away what was typed; Back and Cancel do.
            box.setCanceledOnTouchOutside(false);
            box.setOnDismissListener(d -> onText(accepted[0] ? edit.getText().toString() : null));
            no.setOnClickListener(view -> box.dismiss());
            yes.setOnClickListener(view -> {
                accepted[0] = true;
                box.dismiss();
            });
            edit.setOnEditorActionListener((view, action, event) -> yes.performClick());
            Window window = box.getWindow();
            window.setBackgroundDrawable(new ColorDrawable(Color.TRANSPARENT));
            window.setLayout(dp(300), WindowManager.LayoutParams.WRAP_CONTENT);
            window.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE
                    | WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
            box.show();
            edit.requestFocus();
        });
    }

    private int dp(int value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }

    private GradientDrawable box(int fill, int edge) {
        GradientDrawable box = new GradientDrawable();
        box.setColor(fill);
        box.setStroke(dp(1), edge);
        box.setCornerRadius(dp(3));
        return box;
    }

    private TextView label(String text, int size, Typeface font, int color) {
        TextView label = new TextView(this);
        label.setText(text);
        label.setTypeface(font);
        label.setTextSize(TypedValue.COMPLEX_UNIT_DIP, size);
        label.setTextColor(color);
        label.setGravity(Gravity.CENTER);
        return label;
    }

    private TextView button(String text, Typeface font, int color, Drawable idle, Drawable pressed) {
        TextView button = label(text, 15, font, color);
        StateListDrawable background = new StateListDrawable();
        background.addState(new int[] {android.R.attr.state_pressed}, pressed);
        background.addState(new int[0], idle);
        button.setBackground(background);
        return button;
    }
}
