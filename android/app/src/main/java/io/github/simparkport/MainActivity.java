package io.github.simparkport;

import android.app.NativeActivity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import java.io.File;

/**
 * Thin NativeActivity subclass configuring landscape immersive fullscreen, display cutouts,
 * keep-screen-on, and Android SAF folder picking for first-run SimPark data import before
 * delegating rendering and input to libpark_android.so.
 */
public final class MainActivity extends NativeActivity {
    private static final int REQUEST_PICK_GAME_DIR = 4102;

    private String pickerState = "idle";
    private String pickerDestDir = "";

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            WindowManager.LayoutParams lp = getWindow().getAttributes();
            lp.layoutInDisplayCutoutMode =
                WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
            getWindow().setAttributes(lp);
        }
        applyImmersiveMode();
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) {
            applyImmersiveMode();
        }
    }

    /**
     * Called via JNI from Rust to launch the Android system folder picker and copy the selected
     * {@code SIMPARK/} folder into {@code destDir}.
     */
    public void openGameFolderPicker(final String destDir) {
        synchronized (this) {
            pickerDestDir = destDir != null ? destDir : "";
            pickerState = "picking";
        }
        runOnUiThread(() -> {
            Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE);
            intent.addFlags(
                Intent.FLAG_GRANT_READ_URI_PERMISSION
                    | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
            try {
                startActivityForResult(intent, REQUEST_PICK_GAME_DIR);
            } catch (ActivityNotFoundException e) {
                setPickerState("error:No system folder picker is available on this device.");
            }
        });
    }

    /**
     * Called via JNI from Rust while a folder pick or import is active. Terminal states
     * ({@code done:*}, {@code cancelled}, {@code error:*}) are returned once and reset to
     * {@code idle}.
     */
    public synchronized String pollGameFolderPickerState() {
        String state = pickerState;
        if (state.startsWith("done:")
                || state.equals("cancelled")
                || state.startsWith("error:")) {
            pickerState = "idle";
        }
        return state;
    }

    private synchronized void setPickerState(String state) {
        pickerState = state;
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode != REQUEST_PICK_GAME_DIR) {
            return;
        }
        if (resultCode != RESULT_OK || data == null || data.getData() == null) {
            setPickerState("cancelled");
            return;
        }

        final Uri treeUri = data.getData();
        final String destPath;
        synchronized (this) {
            destPath = pickerDestDir;
            pickerState = "copying:0:0:Scanning folder...";
        }

        Thread worker = new Thread(() -> {
            File dest = new File(destPath);
            try {
                GameDataImporter.importTree(
                    getContentResolver(),
                    treeUri,
                    dest,
                    (done, total, current) ->
                        setPickerState("copying:" + done + ":" + total + ":" + current));
                setPickerState("done:" + dest.getAbsolutePath());
            } catch (Exception e) {
                String msg = e.getMessage();
                if (msg == null || msg.isEmpty()) {
                    msg = e.getClass().getSimpleName();
                }
                setPickerState("error:" + msg);
            }
        }, "simpark-data-import");
        worker.setDaemon(true);
        worker.start();
    }

    private void applyImmersiveMode() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            getWindow().setDecorFitsSystemWindows(false);
            WindowInsetsController controller = getWindow().getInsetsController();
            if (controller != null) {
                controller.hide(WindowInsets.Type.statusBars() | WindowInsets.Type.navigationBars());
                controller.setSystemBarsBehavior(
                    WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            }
        } else {
            @SuppressWarnings("deprecation")
            int flags = View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                | View.SYSTEM_UI_FLAG_FULLSCREEN;
            getWindow().getDecorView().setSystemUiVisibility(flags);
        }
    }
}
