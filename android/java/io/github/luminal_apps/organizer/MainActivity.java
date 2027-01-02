package io.github.luminal_apps.organizer;

import android.app.DatePickerDialog;
import android.app.Dialog;
import android.app.NativeActivity;
import android.app.TimePickerDialog;
import android.content.ActivityNotFoundException;
import android.content.Context;
import android.content.Intent;
import android.content.res.ColorStateList;
import android.content.res.Configuration;
import android.content.res.Resources;
import android.graphics.Color;
import android.graphics.Insets;
import android.graphics.Rect;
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
import android.text.TextUtils;
import android.util.Log;
import android.util.TypedValue;
import android.view.ContextThemeWrapper;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewConfiguration;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.temporal.ChronoUnit;
import java.util.Locale;
import java.util.function.Consumer;

/** The window the Rust code draws in, plus the few things only Java can do. */
public final class MainActivity extends NativeActivity {
    static {
        // NativeActivity opens the library itself; this makes the native methods below findable.
        System.loadLibrary("organizer");
    }

    /** The entered text, or null when cancelled. */
    private static native void onText(String text);

    /** The name and date of "Task adjustments": a null name when cancelled, an empty date for none. */
    private static native void onTask(String name, String when);

    /** The time picked after `pickDate`. */
    private static native void onDate(String when);

    /** A date such as 2027-01-07T14:00 in the words of the app. */
    private static native String dateText(String when, String language, boolean hours24);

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

    /** The colours of a dialog, in the order in which `open_box` in platform.rs sends them. */
    private static final class Colors {
        final int panel, field, fieldEdge, pressed, text, main, mainPressed, title, border, buttonEdge, close,
                focus, faint;

        Colors(int[] sent) {
            int i = 0;
            panel = sent[i++];
            field = sent[i++];
            fieldEdge = sent[i++];
            pressed = sent[i++];
            text = sent[i++];
            main = sent[i++];
            mainPressed = sent[i++];
            // The strip behind the title.
            title = sent[i++];
            // The dialog's edge.
            border = sent[i++];
            // Cancel's edge.
            buttonEdge = sent[i++];
            // The cross while it is pressed.
            close = sent[i++];
            // The edge of the focused field.
            focus = sent[i++];
            // The text of an empty field.
            faint = sent[i++];
        }
    }

    private Dialog dialog;
    /** The date or time picker over the dialog. */
    private Dialog picker;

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
        if (picker != null) {
            picker.dismiss();
        }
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
     * Called from Rust: a text box drawn like the app's own dialogs (`App::dialog_frame`) around a native
     * text field, so every keyboard and language works.
     *
     * @param caption written above the field; may be empty
     * @param sent the colours, see Colors
     */
    void askText(String title, String caption, String initial, String ok, String cancel, int[] sent) {
        runOnUiThread(() -> {
            if (isFinishing() || (dialog != null && dialog.isShowing())) {
                // Rust waits for an answer before it opens another dialog.
                onText(null);
                return;
            }
            Colors colors = new Colors(sent);
            LinearLayout content = dialogContent(title, colors);
            if (!caption.isEmpty()) {
                addCaption(content, caption, colors);
            }
            EditText edit = textField(initial, colors);
            addField(content, edit, caption.isEmpty() ? 16 : 6);
            showDialog(content, edit, ok, cancel, colors, MainActivity::onText);
        });
    }

    /**
     * Called from Rust: "Task adjustments", the same as `App::task_dialog`.
     *
     * @param when a date such as 2027-01-07T14:00, or empty
     * @param language the app's, for the pickers
     * @param sent the colours, see Colors
     */
    void adjustTask(String title, String nameCaption, String name, String dateCaption, String when,
            String noDate, String clearDate, String save, String cancel, String language, int[] sent,
            boolean light, boolean hours24) {
        runOnUiThread(() -> {
            if (isFinishing() || (dialog != null && dialog.isShowing())) {
                // Rust waits for an answer before it opens another dialog.
                onTask(null, "");
                return;
            }
            Colors colors = new Colors(sent);
            LinearLayout content = dialogContent(title, colors);
            addCaption(content, nameCaption, colors);
            EditText edit = textField(name, colors);
            addField(content, edit, 6);

            addCaption(content, dateCaption, colors);
            int fill = colors.field, edge = colors.fieldEdge, pressed = colors.pressed, ink = colors.text;
            Typeface regular = Typeface.createFromAsset(getAssets(), "Inter-Regular.ttf");
            TextView date = label("", 16, regular, ink);
            date.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
            date.setPadding(dp(10), 0, 0, 0);
            ImageView clear = new ImageView(this);
            clear.setImageResource(R.drawable.ic_clear);
            clear.setColorFilter(ink);
            clear.setScaleType(ImageView.ScaleType.CENTER);
            clear.setBackground(states(box(Color.TRANSPARENT, Color.TRANSPARENT, 6), box(pressed, edge, 6)));
            clear.setContentDescription(clearDate);
            LinearLayout field = new LinearLayout(this);
            field.setBackground(states(box(fill, edge, 6), box(pressed, edge, 6)));
            field.addView(date, new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.MATCH_PARENT, 1));
            field.addView(clear, new LinearLayout.LayoutParams(dp(44), LinearLayout.LayoutParams.MATCH_PARENT));
            addField(content, field, 6);

            String[] chosen = {when};
            Runnable show = () -> {
                boolean none = chosen[0].isEmpty();
                date.setTextColor(none ? colors.faint : ink);
                date.setText(none ? noDate : dateText(chosen[0], language, hours24));
                clear.setVisibility(none ? View.GONE : View.VISIBLE);
            };
            show.run();
            clear.setOnClickListener(view -> {
                chosen[0] = "";
                show.run();
            });
            field.setOnClickListener(view -> pickDateTime(chosen[0], language, light, hours24, picked -> {
                chosen[0] = picked;
                show.run();
            }));
            showDialog(content, edit, save, cancel, colors, text -> onTask(text, chosen[0]));
        });
    }

    /** Called from Rust: the pickers by themselves, over a window that Rust draws. */
    void pickDate(String when, String language, boolean light, boolean hours24) {
        runOnUiThread(() -> {
            if (!isFinishing()) {
                pickDateTime(when, language, light, hours24, MainActivity::onDate);
            }
        });
    }

    /** Android's date picker, then its time picker. Cancelling either one changes nothing. */
    private void pickDateTime(String when, String language, boolean light, boolean hours24, Consumer<String> done) {
        if (picker != null && picker.isShowing()) {
            return;
        }
        LocalDateTime start = when.isEmpty()
                ? LocalDateTime.now().truncatedTo(ChronoUnit.HOURS).plusHours(1) : LocalDateTime.parse(when);
        Context context = inLanguage(language);
        int style = light ? R.style.PickerLight : R.style.PickerDark;
        picker = new DatePickerDialog(context, style, (dateView, year, month, day) -> {
            // Android counts months from 0.
            LocalDate date = LocalDate.of(year, month + 1, day);
            picker = new TimePickerDialog(context, style,
                    (timeView, hour, minute) -> done.accept(date.atTime(hour, minute).toString()),
                    start.getHour(), start.getMinute(), hours24);
            picker.show();
        }, start.getYear(), start.getMonthValue() - 1, start.getDayOfMonth());
        picker.show();
    }

    /** For Android's own windows: they follow the phone's language, and the app may be set to another one. */
    private Context inLanguage(String language) {
        Locale phone = Resources.getSystem().getConfiguration().getLocales().get(0);
        // The country stays: it decides which day a week starts with.
        Locale locale = phone.getLanguage().equals(language) ? phone
                : new Locale.Builder().setLanguage(language).setRegion(phone.getCountry()).build();
        // The pickers take some of their words from here instead of the context.
        Locale.setDefault(locale);
        Configuration change = new Configuration();
        // Zero means unchanged; a new Configuration has 1, which would undo the phone's text size.
        change.fontScale = 0;
        change.setLocale(locale);
        ContextThemeWrapper context = new ContextThemeWrapper(this, 0);
        context.applyOverrideConfiguration(change);
        return context;
    }

    /** The inside of a dialog, with its title and the cross in the strip on top. */
    private LinearLayout dialogContent(String title, Colors colors) {
        TextView heading = label(title, 17, Typeface.createFromAsset(getAssets(), "Inter-SemiBold.ttf"), colors.text);
        heading.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
        heading.setPadding(dp(13), 0, 0, 0);
        heading.setSingleLine();
        heading.setEllipsize(TextUtils.TruncateAt.END);
        ImageView cross = new ImageView(this);
        cross.setId(R.id.close);
        cross.setImageResource(R.drawable.ic_close);
        cross.setImageTintList(new ColorStateList(
                new int[][] {{android.R.attr.state_pressed}, {}}, new int[] {Color.WHITE, colors.text}));
        cross.setScaleType(ImageView.ScaleType.CENTER);
        cross.setBackground(states(new ColorDrawable(Color.TRANSPARENT), topCorners(colors.close, 0, 7)));
        LinearLayout strip = new LinearLayout(this);
        strip.setBackground(topCorners(colors.title, 7, 7));
        strip.addView(heading, new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.MATCH_PARENT, 1));
        strip.addView(cross, new LinearLayout.LayoutParams(dp(44), LinearLayout.LayoutParams.MATCH_PARENT));
        LinearLayout content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        // The dialog's edge.
        content.setPadding(dp(1), dp(1), dp(1), dp(1));
        content.addView(strip, new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(40)));
        return content;
    }

    private GradientDrawable topCorners(int fill, int left, int right) {
        float l = dp(left), r = dp(right);
        GradientDrawable shape = new GradientDrawable();
        shape.setColor(fill);
        shape.setCornerRadii(new float[] {l, l, r, r, 0, 0, 0, 0});
        return shape;
    }

    /** The name of a field, above it. */
    private TextView addCaption(LinearLayout content, String text, Colors colors) {
        TextView caption = label(text, 14, Typeface.createFromAsset(getAssets(), "Inter-Regular.ttf"), colors.text);
        caption.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams line = new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(18));
        line.setMargins(dp(15), dp(12), dp(15), 0);
        content.addView(caption, line);
        return caption;
    }

    private void addField(LinearLayout content, View field, int above) {
        LinearLayout.LayoutParams size = new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT,
                // A text field is as high as its text, within the limits set in textField.
                field instanceof EditText ? LinearLayout.LayoutParams.WRAP_CONTENT : dp(44));
        size.setMargins(dp(15), dp(above), dp(15), 0);
        content.addView(field, size);
    }

    /** A field for a name of one or several lines: Enter starts a new one. */
    private EditText textField(String initial, Colors colors) {
        int fill = colors.field, edge = colors.fieldEdge, ink = colors.text;
        EditText edit = new EditText(new ContextThemeWrapper(this, R.style.Dialog)) {
            /**
             * One Back closes the box for a new name, keyboard and all. In the adjustments the first Back only
             * hides the keyboard, as usual in Android.
             */
            @Override
            public boolean onKeyPreIme(int code, KeyEvent event) {
                if (!initial.isEmpty() || code != KeyEvent.KEYCODE_BACK) {
                    return super.onKeyPreIme(code, event);
                }
                if (event.getAction() == KeyEvent.ACTION_UP && !event.isCanceled()) {
                    dialog.dismiss();
                }
                return true;
            }
        };
        edit.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
                | InputType.TYPE_TEXT_FLAG_AUTO_CORRECT | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        edit.setImeOptions(EditorInfo.IME_ACTION_NONE | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        edit.setFilters(new InputFilter[] {new InputFilter.LengthFilter(5000)});
        edit.setTypeface(Typeface.createFromAsset(getAssets(), "Inter-Regular.ttf"));
        edit.setTextSize(TypedValue.COMPLEX_UNIT_DIP, 16);
        edit.setTextColor(ink);
        StateListDrawable background = new StateListDrawable();
        background.addState(new int[] {android.R.attr.state_focused}, box(fill, colors.focus, 6));
        background.addState(new int[0], box(fill, edge, 6));
        edit.setBackground(background);
        edit.setMinHeight(dp(44));
        edit.setPadding(dp(10), dp(10), dp(10), dp(10));
        // One line at first, as high as the other fields. It grows with the text.
        edit.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
        edit.setMaxLines(8);
        // A longer text scrolls in the field, not the dialog around it.
        edit.setOnTouchListener((view, event) -> {
            if (view.canScrollVertically(1) || view.canScrollVertically(-1)) {
                view.getParent().requestDisallowInterceptTouchEvent(true);
            }
            return false;
        });
        if (Build.VERSION.SDK_INT >= 29) {
            GradientDrawable cursor = new GradientDrawable();
            cursor.setColor(ink);
            cursor.setSize(dp(2), 0);
            edit.setTextCursorDrawable(cursor);
        }
        edit.setText(initial);
        return edit;
    }

    /** Adds the buttons and shows the dialog. The answer is the text of `edit`, or null when cancelled. */
    private void showDialog(LinearLayout content, EditText edit, String ok, String cancel, Colors colors,
            Consumer<String> answer) {
        int panel = colors.panel, pressed = colors.pressed, ink = colors.text;
        int main = colors.main, mainPressed = colors.mainPressed;
        int border = colors.border, edge = colors.buttonEdge;
        Typeface regular = Typeface.createFromAsset(getAssets(), "Inter-Regular.ttf");
        TextView no = button(cancel, regular, ink, box(panel, edge, 20), box(pressed, edge, 20));
        TextView yes = button(ok, regular, Color.WHITE, box(main, main, 20), box(mainPressed, mainPressed, 20));
        LinearLayout buttons = new LinearLayout(this);
        buttons.setGravity(Gravity.END);
        LinearLayout.LayoutParams size = new LinearLayout.LayoutParams(dp(104), dp(40));
        size.setMarginStart(dp(6));
        buttons.addView(no, size);
        buttons.addView(yes, size);
        LinearLayout.LayoutParams row = new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(40));
        row.setMargins(dp(15), dp(16), dp(15), dp(15));
        content.addView(buttons, row);

        // On a phone held sideways the keyboard leaves less room than the dialog needs.
        ScrollView scroll = new ScrollView(this);
        scroll.addView(content);

        boolean[] accepted = {false};
        int slop = ViewConfiguration.get(this).getScaledTouchSlop();
        Dialog box = new Dialog(this, R.style.Dialog) {
            private float downX, downY;

            /** A tap anywhere but on the field takes the focus from it and hides the keyboard. */
            @Override
            public boolean dispatchTouchEvent(MotionEvent event) {
                // First the button or field under the finger: without the keyboard the dialog moves.
                boolean handled = super.dispatchTouchEvent(event);
                float x = event.getX(), y = event.getY();
                if (event.getActionMasked() == MotionEvent.ACTION_DOWN) {
                    downX = x;
                    downY = y;
                } else if (event.getActionMasked() == MotionEvent.ACTION_UP && edit.hasFocus()
                        && Math.hypot(x - downX, y - downY) <= slop) {
                    Rect field = new Rect();
                    edit.getGlobalVisibleRect(field);
                    if (!field.contains((int) x, (int) y)) {
                        // Something else must take it, or Android gives it back.
                        content.setFocusableInTouchMode(true);
                        content.requestFocus();
                        getSystemService(InputMethodManager.class).hideSoftInputFromWindow(edit.getWindowToken(), 0);
                    }
                }
                return handled;
            }
        };
        dialog = box;
        box.setContentView(scroll);
        // A stray tap must not throw away what was typed; Back and Cancel do.
        box.setCanceledOnTouchOutside(false);
        box.setOnDismissListener(d -> answer.accept(accepted[0] ? edit.getText().toString() : null));
        no.setOnClickListener(view -> box.dismiss());
        content.findViewById(R.id.close).setOnClickListener(view -> box.dismiss());
        content.findViewById(R.id.close).setContentDescription(cancel);
        yes.setOnClickListener(view -> {
            accepted[0] = true;
            box.dismiss();
        });
        Window window = box.getWindow();
        // As the window's own background it casts Android's shadow.
        window.setBackgroundDrawable(box(panel, border, 8));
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

    /** Called from Rust. The browser loads the page, so the app needs no permission. */
    boolean openPage(String url) {
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)));
            return true;
        } catch (ActivityNotFoundException e) {
            Log.e("organizer", "no browser", e);
            return false;
        }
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

    private GradientDrawable box(int fill, int edge, int radius) {
        GradientDrawable box = new GradientDrawable();
        box.setColor(fill);
        box.setStroke(dp(1), edge);
        box.setCornerRadius(dp(radius));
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
        button.setBackground(states(idle, pressed));
        return button;
    }

    private static Drawable states(Drawable idle, Drawable pressed) {
        StateListDrawable background = new StateListDrawable();
        background.addState(new int[] {android.R.attr.state_pressed}, pressed);
        background.addState(new int[0], idle);
        return background;
    }
}
