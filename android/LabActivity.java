package dev.gpui.mobile;

import android.os.Build;
import android.os.Bundle;
import android.view.DisplayCutout;
import android.view.WindowManager.LayoutParams;

/** Draws behind the system bars and tells the app how much room they take. */
public final class LabActivity extends GpuiInputActivity {
    private static native void insets(float top, float bottom);

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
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

    /** NativeActivity cannot start twice in one process, so leaving keeps it alive. */
    @Override public void onBackPressed() {
        moveTaskToBack(true);
    }
}
