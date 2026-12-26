package dev.gpui.mobile;

import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.res.Configuration;
import android.graphics.Point;
import android.hardware.Sensor;
import android.hardware.SensorEvent;
import android.hardware.SensorEventListener;
import android.hardware.SensorManager;
import android.os.Build;
import android.os.Bundle;
import android.os.Process;
import android.os.SystemClock;
import android.os.VibrationAttributes;
import android.os.VibrationEffect;
import android.os.VibrationEffect.Composition;
import android.os.Vibrator;
import android.view.DisplayCutout;
import android.view.Surface;
import android.view.WindowManager.LayoutParams;
import java.io.File;

/** Draws behind the system bars, tells the app how much room they take, and feels for its toys. */
public final class LabActivity extends GpuiInputActivity implements SensorEventListener {
    private static native void insets(float top, float bottom);
    /** What pulls at loose things in the phone, to the right, up and out of the screen, in m/s². */
    private static native void pulled(float x, float y, float z);
    /** The angle between the halves in degrees, and whether the fold runs across the screen. */
    private static native void folded(float angle, boolean across);

    /** The least time between two knocks that the hand can tell apart, in milliseconds. */
    private static final long APART = 35;
    /** From this width in dp on, a phone that folds does so like a book. */
    private static final int BOOK = 580;
    /** How long Android takes to settle after it changed screens, in milliseconds. */
    private static final long SETTLE = 600;

    /** GPUI starts only once in a process. A second start would close as soon as it opened. */
    private static boolean spent;

    private boolean listening;
    private boolean resumed;
    /** The shorter side of the screen in use, in pixels, which tells it from the other one. */
    private int screen;
    private long knocked;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (spent) {
            // The app was opened again before its last process was gone.
            startActivity(Intent.makeRestartActivityTask(getComponentName()));
            Process.killProcess(Process.myPid());
        }
        spent = true;
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            LayoutParams params = getWindow().getAttributes();
            params.layoutInDisplayCutoutMode = Build.VERSION.SDK_INT >= Build.VERSION_CODES.R
                    ? LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
                    : LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
            getWindow().setAttributes(params);
        }
        getWindow().getDecorView().setOnApplyWindowInsetsListener((view, insets) -> {
            float density = getResources().getDisplayMetrics().density;
            int top = insets.getSystemWindowInsetTop();
            int bottom = insets.getSystemWindowInsetBottom();
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                DisplayCutout cutout = insets.getDisplayCutout();
                if (cutout != null) {
                    top = Math.max(top, cutout.getSafeInsetTop());
                    bottom = Math.max(bottom, cutout.getSafeInsetBottom());
                }
            }
            insets(top / density, bottom / density);
            return view.onApplyWindowInsets(insets);
        });
    }

    @Override protected void onResume() {
        super.onResume();
        resumed = true;
        attend();
    }

    @Override protected void onDestroy() {
        super.onDestroy();
        // It closed while it started, rather than crashed.
        new File(getFilesDir(), "renderer-starting").delete();
        // Android may keep the process for the next launch, which it is of no use to.
        Process.killProcess(Process.myPid());
    }

    @Override protected void onPause() {
        resumed = false;
        attend();
        super.onPause();
    }

    /** Called by the app. A screen that turned or went dark would spoil a toy played by tilting. */
    void listen(boolean on) {
        runOnUiThread(() -> {
            listening = on;
            screen = screen();
            lock();
            if (on) getWindow().addFlags(LayoutParams.FLAG_KEEP_SCREEN_ON);
            else getWindow().clearFlags(LayoutParams.FLAG_KEEP_SCREEN_ON);
            attend();
        });
    }

    private void lock() {
        setRequestedOrientation(listening ? ActivityInfo.SCREEN_ORIENTATION_LOCKED
                : ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED);
    }

    private int screen() {
        Point size = new Point();
        getWindowManager().getDefaultDisplay().getRealSize(size);
        return Math.min(size.x, size.y);
    }

    @Override public void onConfigurationChanged(Configuration config) {
        super.onConfigurationChanged(config);
        if (!listening || screen() == screen) return;
        // The phone was opened or shut. The lock is still on how the other screen was held, and
        // Android would show bars beside the app for that.
        screen = screen();
        setRequestedOrientation(ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED);
        getWindow().getDecorView().postDelayed(this::lock, SETTLE);
    }

    private void attend() {
        SensorManager sensors = getSystemService(SensorManager.class);
        sensors.unregisterListener(this);
        if (!listening || !resumed) return;
        attend(sensors, Sensor.TYPE_ACCELEROMETER);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) attend(sensors, Sensor.TYPE_HINGE_ANGLE);
    }

    private void attend(SensorManager sensors, int kind) {
        Sensor sensor = sensors.getDefaultSensor(kind);
        if (sensor != null) sensors.registerListener(this, sensor, 10_000);
    }

    @Override public void onSensorChanged(SensorEvent event) {
        int turn = getWindowManager().getDefaultDisplay().getRotation();
        if (event.sensor.getType() == Sensor.TYPE_HINGE_ANGLE) {
            boolean book = getResources().getConfiguration().smallestScreenWidthDp >= BOOK;
            boolean turned = turn == Surface.ROTATION_90 || turn == Surface.ROTATION_270;
            folded(event.values[0], book == turned);
            return;
        }
        // It tells what holds the phone up, which is the opposite of what pulls at what is in it.
        float x = -event.values[0];
        float y = -event.values[1];
        float z = -event.values[2];
        switch (turn) {
            case Surface.ROTATION_90: pulled(-y, x, z); break;
            case Surface.ROTATION_180: pulled(-x, -y, z); break;
            case Surface.ROTATION_270: pulled(y, -x, z); break;
            default: pulled(x, y, z);
        }
    }

    @Override public void onAccuracyChanged(Sensor sensor, int accuracy) {}

    /** Called by the app. Follows the system's setting for vibration on touch where it can. */
    void buzz(float strength) {
        long now = SystemClock.uptimeMillis();
        if (now - knocked < APART) return;
        Vibrator vibrator = getSystemService(Vibrator.class);
        if (vibrator == null || !vibrator.hasVibrator()) return;
        knocked = now;
        float scale = Math.max(0.05f, Math.min(1f, strength));
        VibrationEffect effect;
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R
                && vibrator.areAllPrimitivesSupported(Composition.PRIMITIVE_CLICK, Composition.PRIMITIVE_TICK)) {
            int kind = scale < 0.3f ? Composition.PRIMITIVE_TICK : Composition.PRIMITIVE_CLICK;
            effect = VibrationEffect.startComposition().addPrimitive(kind, scale).compose();
        } else {
            effect = VibrationEffect.createOneShot(12, Math.max(1, Math.round(255 * scale)));
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            vibrator.vibrate(effect, VibrationAttributes.createForUsage(VibrationAttributes.USAGE_TOUCH));
        } else {
            vibrator.vibrate(effect);
        }
    }

    /** NativeActivity cannot start twice in one process, so leaving keeps it alive. */
    @Override public void onBackPressed() {
        moveTaskToBack(true);
    }
}
