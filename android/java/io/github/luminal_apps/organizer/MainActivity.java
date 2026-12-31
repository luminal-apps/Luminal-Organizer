package io.github.luminal_apps.organizer;

import android.app.Dialog;
import android.app.NativeActivity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.graphics.Color;
import android.graphics.Insets;
import android.graphics.Typeface;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.StateListDrawable;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.text.InputFilter;
import android.text.InputType;
import android.util.Log;
import android.util.TypedValue;
import android.view.ContextThemeWrapper;
import android.view.Gravity;
import android.view.HapticFeedbackConstants;
import android.view.KeyEvent;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.time.LocalDate;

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

    /** The user chose where to export. Rust answers with writeExport. */
    private static native void onExportPicked(String uri);

    private static native void onExported(boolean ok);

    /** The content of the file to import, or null when it can't be read. */
    private static native void onImport(byte[] data);

    private static final int EXPORT = 1;
    private static final int IMPORT = 2;
    /** Far above any real export; keeps a wrongly picked video out of memory. */
    private static final int MAX_IMPORT = 16 << 20;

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

    /** Called from Rust when a held row is lifted. Needs no permission, and follows the phone's settings. */
    void vibrate() {
        runOnUiThread(() -> getWindow().getDecorView().performHapticFeedback(HapticFeedbackConstants.LONG_PRESS));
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
     * @param caption written above the field; may be empty
     * @param colors panel, sunken, edge, pressed, text, main button
     */
    void askText(String title, String caption, String initial, String ok, String cancel, int[] colors) {
        runOnUiThread(() -> {
            if (isFinishing() || (dialog != null && dialog.isShowing())) {
                return;
            }
            LinearLayout content = dialogContent(title, colors);
            if (!caption.isEmpty()) {
                addCaption(content, caption, colors);
            }
            EditText edit = textField(initial, colors);
            addField(content, edit, caption.isEmpty() ? 12 : 6);
            showDialog(content, edit, ok, cancel, colors);
        });
    }

    /**
     * Called from Rust: "Task adjustments", the same as `App::task_dialog`. The date is a placeholder.
     *
     * @param colors as in askText
     */
    void adjustTask(String title, String nameCaption, String name, String dateCaption, String date,
            String save, String cancel, int[] colors) {
        runOnUiThread(() -> {
            if (isFinishing() || (dialog != null && dialog.isShowing())) {
                return;
            }
            LinearLayout content = dialogContent(title, colors);
            addCaption(content, nameCaption, colors);
            EditText edit = textField(name, colors);
            addField(content, edit, 6);

            addCaption(content, dateCaption, colors).setAlpha(0.5f);
            TextView inactive = label(date, 16, Typeface.createFromAsset(getAssets(), "Inter-Regular.ttf"), colors[4]);
            inactive.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
            inactive.setPadding(dp(10), 0, dp(10), 0);
            inactive.setBackground(box(Color.TRANSPARENT, colors[2]));
            inactive.setAlpha(0.5f);
            inactive.setEnabled(false);
            addField(content, inactive, 6);
            showDialog(content, edit, save, cancel, colors);
        });
    }

    /** The inside of a dialog, with its title. */
    private LinearLayout dialogContent(String title, int[] colors) {
        TextView heading = label(title, 16, Typeface.createFromAsset(getAssets(), "Inter-Medium.ttf"), colors[4]);
        heading.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
        heading.setPadding(dp(15), dp(10), dp(15), 0);
        LinearLayout content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        content.setPadding(dp(1), dp(1), dp(1), dp(1));
        content.addView(heading, new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(40)));
        return content;
    }

    /** The name of a field, above it. */
    private TextView addCaption(LinearLayout content, String text, int[] colors) {
        TextView caption = label(text, 14, Typeface.createFromAsset(getAssets(), "Inter-Regular.ttf"), colors[4]);
        caption.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams line = new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(18));
        line.setMargins(dp(15), dp(12), dp(15), 0);
        content.addView(caption, line);
        return caption;
    }

    private void addField(LinearLayout content, View field, int above) {
        LinearLayout.LayoutParams size = new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(44));
        size.setMargins(dp(15), dp(above), dp(15), 0);
        content.addView(field, size);
    }

    private EditText textField(String initial, int[] colors) {
        int sunken = colors[1], edge = colors[2], ink = colors[4];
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
        edit.setTypeface(Typeface.createFromAsset(getAssets(), "Inter-Regular.ttf"));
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
        return edit;
    }

    /** Adds the buttons and shows the dialog. The text of `edit` is the answer. */
    private void showDialog(LinearLayout content, EditText edit, String ok, String cancel, int[] colors) {
        int panel = colors[0], edge = colors[2], pressed = colors[3], ink = colors[4], main = colors[5];
        Typeface regular = Typeface.createFromAsset(getAssets(), "Inter-Regular.ttf");
        TextView no = button(cancel, regular, ink, box(panel, edge), box(pressed, edge));
        TextView yes = button(ok, regular, Color.WHITE, box(main, main), box(pressed, main));
        LinearLayout buttons = new LinearLayout(this);
        buttons.setGravity(Gravity.END);
        LinearLayout.LayoutParams size = new LinearLayout.LayoutParams(dp(104), dp(40));
        size.setMarginStart(dp(8));
        buttons.addView(no, size);
        buttons.addView(yes, size);
        LinearLayout.LayoutParams row = new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(40));
        row.setMargins(dp(15), dp(16), dp(15), dp(14));
        content.addView(buttons, row);

        // On a phone held sideways the keyboard leaves less room than the dialog needs.
        ScrollView scroll = new ScrollView(this);
        scroll.setBackground(box(panel, edge));
        scroll.addView(content);

        boolean[] accepted = {false};
        Dialog box = new Dialog(this, R.style.Dialog);
        dialog = box;
        box.setContentView(scroll);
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
        // A new name is typed right away. One that is there already may be only looked at: no keyboard until a tap.
        boolean typing = edit.length() == 0;
        window.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE
                | (typing ? WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE
                        : WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_HIDDEN));
        // Something else must take the focus, or Android gives it to the field.
        content.setFocusableInTouchMode(!typing);
        content.setDefaultFocusHighlightEnabled(false);
        box.show();
        (typing ? edit : content).requestFocus();
    }

    /** Called from Rust. The system's file picker gives access to the picked file only, so no permission is needed. */
    void pickExport() {
        Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                .setType("application/json")
                .putExtra(Intent.EXTRA_TITLE, "luminal-organizer-" + LocalDate.now() + ".json");
        runOnUiThread(() -> {
            if (!pick(intent, EXPORT)) {
                onExported(false);
            }
        });
    }

    /** Called from Rust. Any type of file, because not every Android version and app knows JSON. */
    void pickImport() {
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*");
        runOnUiThread(() -> {
            if (!pick(intent, IMPORT)) {
                onImport(null);
            }
        });
    }

    private boolean pick(Intent intent, int request) {
        try {
            startActivityForResult(intent, request);
            return true;
        } catch (ActivityNotFoundException e) {
            Log.e("organizer", "no file picker", e);
            return false;
        }
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        Uri uri = result == RESULT_OK && data != null ? data.getData() : null;
        if (uri == null) {
            return;
        }
        if (request == EXPORT) {
            onExportPicked(uri.toString());
        } else if (request == IMPORT) {
            // The file may be in a cloud, so not on the UI thread.
            new Thread(() -> onImport(read(uri))).start();
        }
    }

    private byte[] read(Uri uri) {
        try (InputStream in = getContentResolver().openInputStream(uri)) {
            if (in == null) {
                return null;
            }
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buffer = new byte[1 << 16];
            for (int n; (n = in.read(buffer)) >= 0; ) {
                out.write(buffer, 0, n);
                if (out.size() > MAX_IMPORT) {
                    Log.e("organizer", "the file to import is too large");
                    return null;
                }
            }
            return out.toByteArray();
        } catch (IOException | RuntimeException e) {
            Log.e("organizer", "reading the import", e);
            return null;
        }
    }

    /** Called from Rust. */
    void writeExport(String uri, byte[] data) {
        new Thread(() -> {
            boolean ok = false;
            // "t" empties a longer file that is being replaced.
            try (OutputStream out = getContentResolver().openOutputStream(Uri.parse(uri), "wt")) {
                if (out != null) {
                    out.write(data);
                    out.flush();
                    ok = true;
                }
            } catch (IOException | RuntimeException e) {
                Log.e("organizer", "writing the export", e);
                ok = false;
            }
            onExported(ok);
        }).start();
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
