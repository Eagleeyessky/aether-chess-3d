package com.chivalrychess.chess;

import android.app.AlertDialog;
import android.app.GameManager;
import android.app.GameState;
import android.app.NativeActivity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.graphics.Insets;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.os.VibratorManager;
import android.text.InputType;
import android.view.Display;
import android.view.DisplayCutout;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicReference;

// 100% PURE NATIVE VULKAN ANDROID HOST (ZERO WebView, ZERO Chromium, ZERO JavaScript!)
// Unlocks 120Hz display refresh rate, sustained Adreno Game Mode, edge-to-edge fullscreen,
// real WindowInsets cutouts, Android IME/Clipboard/Native text prompt, Back gesture & haptics.
public class MainActivity extends NativeActivity {
    private float maxDisplayHz = 120f;
    private Vibrator cachedVibrator = null;
    private boolean supportsLraPrimitives = false;
    private boolean supportsLraLowTick = false;
    private AudioManager audioManager = null;
    private AudioFocusRequest audioFocusRequest = null;
    private final AudioManager.OnAudioFocusChangeListener audioFocusListener = focusChange -> {
        // Gracefully handle Android audio focus transitions (calls, navigation prompts, etc.).
    };
    private volatile int safeInsetTop = 0;
    private volatile int safeInsetBottom = 0;
    private volatile int safeInsetLeft = 0;
    private volatile int safeInsetRight = 0;
    private final AtomicBoolean backPressedPending = new AtomicBoolean(false);
    private final AtomicReference<String> pendingPromptResult = new AtomicReference<>(null);
    private final AtomicReference<String> pendingOAuthCallback = new AtomicReference<>(null);
    private OnBackInvokedCallback backCallback = null;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        captureOAuthIntent(getIntent());
        initVibrator();
        configureHighRefreshRate();
        configureGameMode();
        installWindowInsetsListener();
        registerBackHandler();
        applyImmersiveMode();
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        captureOAuthIntent(intent);
    }

    private void captureOAuthIntent(Intent intent) {
        if (intent == null) return;
        try {
            Uri data = intent.getData();
            if (data != null
                && "chivalrychess".equals(data.getScheme())
                && "oauth".equals(data.getHost())) {
                pendingOAuthCallback.set(data.toString());
            }
        } catch (Throwable ignored) {}
    }

    @Override
    protected void onResume() {
        super.onResume();
        requestGameAudioFocus();
    }

    @Override
    protected void onPause() {
        abandonGameAudioFocus();
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        abandonGameAudioFocus();
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU && backCallback != null) {
            try {
                getOnBackInvokedDispatcher().unregisterOnBackInvokedCallback(backCallback);
            } catch (Throwable ignored) {}
        }
        super.onDestroy();
    }

    private void requestGameAudioFocus() {
        try {
            if (audioManager == null) {
                audioManager = (AudioManager) getSystemService(Context.AUDIO_SERVICE);
            }
            if (audioManager == null) return;
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                if (audioFocusRequest == null) {
                    AudioAttributes attrs = new AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_GAME)
                        .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                        .build();
                    audioFocusRequest = new AudioFocusRequest.Builder(
                            AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_MAY_DUCK
                        )
                        .setAudioAttributes(attrs)
                        .setAcceptsDelayedFocusGain(false)
                        .setOnAudioFocusChangeListener(audioFocusListener)
                        .build();
                }
                audioManager.requestAudioFocus(audioFocusRequest);
            }
        } catch (Throwable ignored) {}
    }

    private void abandonGameAudioFocus() {
        try {
            if (audioManager != null
                && Build.VERSION.SDK_INT >= Build.VERSION_CODES.O
                && audioFocusRequest != null) {
                audioManager.abandonAudioFocusRequest(audioFocusRequest);
            }
        } catch (Throwable ignored) {}
    }

    private void initVibrator() {
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                VibratorManager vm = (VibratorManager) getSystemService(Context.VIBRATOR_MANAGER_SERVICE);
                if (vm != null) {
                    cachedVibrator = vm.getDefaultVibrator();
                }
            } else {
                cachedVibrator = (Vibrator) getSystemService(Context.VIBRATOR_SERVICE);
            }
            if (cachedVibrator != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                supportsLraPrimitives = cachedVibrator.areAllPrimitivesSupported(
                    VibrationEffect.Composition.PRIMITIVE_CLICK,
                    VibrationEffect.Composition.PRIMITIVE_THUD
                );
                supportsLraLowTick = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
                    && cachedVibrator.areAllPrimitivesSupported(
                        VibrationEffect.Composition.PRIMITIVE_LOW_TICK
                    );
            }
        } catch (Throwable ignored) {
            supportsLraPrimitives = false;
            supportsLraLowTick = false;
        }
    }

    private void installWindowInsetsListener() {
        try {
            View decor = getWindow().getDecorView();
            decor.setOnApplyWindowInsetsListener((v, insets) -> {
                updateSafeInsets(insets);
                return v.onApplyWindowInsets(insets);
            });
            decor.requestApplyInsets();
        } catch (Throwable ignored) {}
    }

    private void updateSafeInsets(WindowInsets insets) {
        if (insets == null) return;
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                Insets cut = insets.getInsets(WindowInsets.Type.displayCutout());
                Insets sys = insets.getInsetsIgnoringVisibility(WindowInsets.Type.systemBars());
                safeInsetTop = Math.max(cut.top, sys.top);
                safeInsetBottom = Math.max(cut.bottom, sys.bottom);
                safeInsetLeft = Math.max(cut.left, sys.left);
                safeInsetRight = Math.max(cut.right, sys.right);
            } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                DisplayCutout cutout = insets.getDisplayCutout();
                if (cutout != null) {
                    safeInsetTop = cutout.getSafeInsetTop();
                    safeInsetBottom = cutout.getSafeInsetBottom();
                    safeInsetLeft = cutout.getSafeInsetLeft();
                    safeInsetRight = cutout.getSafeInsetRight();
                }
            }
        } catch (Throwable ignored) {}
    }

    private void registerBackHandler() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            try {
                backCallback = () -> backPressedPending.set(true);
                getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                    OnBackInvokedDispatcher.PRIORITY_DEFAULT,
                    backCallback
                );
            } catch (Throwable ignored) {}
        }
    }

    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        backPressedPending.set(true);
    }

    public boolean consumeBackPress() {
        return backPressedPending.getAndSet(false);
    }

    public void finishApp() {
        runOnUiThread(() -> {
            try {
                finish();
            } catch (Throwable ignored) {}
        });
    }

    public int getSafeInsetTop() { return safeInsetTop; }
    public int getSafeInsetBottom() { return safeInsetBottom; }
    public int getSafeInsetLeft() { return safeInsetLeft; }
    public int getSafeInsetRight() { return safeInsetRight; }

    public void showSoftInput() {
        runOnUiThread(() -> {
            try {
                View decor = getWindow().getDecorView();
                decor.setFocusable(true);
                decor.setFocusableInTouchMode(true);
                decor.requestFocus();
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                    WindowInsetsController c = getWindow().getInsetsController();
                    if (c != null) {
                        c.show(WindowInsets.Type.ime());
                        return;
                    }
                }
                InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
                if (imm != null) {
                    imm.showSoftInput(decor, InputMethodManager.SHOW_IMPLICIT);
                }
            } catch (Throwable ignored) {}
        });
    }

    public void hideSoftInput() {
        runOnUiThread(() -> {
            try {
                View decor = getWindow().getDecorView();
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                    WindowInsetsController c = getWindow().getInsetsController();
                    if (c != null) {
                        c.hide(WindowInsets.Type.ime());
                    }
                }
                InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
                if (imm != null && decor.getWindowToken() != null) {
                    imm.hideSoftInputFromWindow(decor.getWindowToken(), 0);
                }
            } catch (Throwable ignored) {}
        });
    }

    public void promptTextInput(final String title, final String initialText, final boolean isPassword) {
        runOnUiThread(() -> {
            try {
                final EditText input = new EditText(MainActivity.this);
                input.setSingleLine(true);
                if (isPassword) {
                    input.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD);
                } else {
                    input.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
                }
                if (initialText != null) {
                    input.setText(initialText);
                    input.setSelection(initialText.length());
                }
                AlertDialog dlg = new AlertDialog.Builder(MainActivity.this, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                    .setTitle(title != null ? title : "Enter Text")
                    .setView(input)
                    .setPositiveButton("OK", (d, which) -> {
                        pendingPromptResult.set(input.getText() != null ? input.getText().toString() : "");
                        applyImmersiveMode();
                    })
                    .setNegativeButton("Cancel", (d, which) -> applyImmersiveMode())
                    .setOnCancelListener(d -> applyImmersiveMode())
                    .create();
                if (dlg.getWindow() != null) {
                    dlg.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE);
                }
                dlg.show();
                input.requestFocus();
            } catch (Throwable ignored) {}
        });
    }

    public String pollPromptResult() {
        return pendingPromptResult.getAndSet(null);
    }

    public String pollOAuthCallbackUrl() {
        return pendingOAuthCallback.getAndSet(null);
    }

    public void openExternalUrl(final String url) {
        if (url == null || url.isEmpty()) return;
        runOnUiThread(() -> {
            try {
                Intent intent = new Intent(Intent.ACTION_VIEW, Uri.parse(url));
                intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                startActivity(intent);
            } catch (Throwable ignored) {}
        });
    }

    public void shareText(final String title, final String text) {
        if (text == null) return;
        runOnUiThread(() -> {
            try {
                Intent send = new Intent(Intent.ACTION_SEND);
                send.setType("text/plain");
                if (title != null && !title.isEmpty()) {
                    send.putExtra(Intent.EXTRA_SUBJECT, title);
                }
                send.putExtra(Intent.EXTRA_TEXT, text);
                Intent chooser = Intent.createChooser(
                    send,
                    title != null && !title.isEmpty() ? title : "Share"
                );
                chooser.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                startActivity(chooser);
            } catch (Throwable ignored) {}
        });
    }

    public String getClipboardText() {
        final AtomicReference<String> out = new AtomicReference<>("");
        final CountDownLatch latch = new CountDownLatch(1);
        runOnUiThread(() -> {
            try {
                ClipboardManager cm = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
                if (cm != null && cm.hasPrimaryClip()) {
                    ClipData clip = cm.getPrimaryClip();
                    if (clip != null && clip.getItemCount() > 0) {
                        CharSequence cs = clip.getItemAt(0).coerceToText(MainActivity.this);
                        if (cs != null) {
                            out.set(cs.toString());
                        }
                    }
                }
            } catch (Throwable ignored) {
            } finally {
                latch.countDown();
            }
        });
        try {
            latch.await(250, TimeUnit.MILLISECONDS);
        } catch (InterruptedException ignored) {}
        return out.get();
    }

    public void setClipboardText(final String text) {
        if (text == null) return;
        runOnUiThread(() -> {
            try {
                ClipboardManager cm = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
                if (cm != null) {
                    cm.setPrimaryClip(ClipData.newPlainText("ChivalryChess", text));
                }
            } catch (Throwable ignored) {}
        });
    }

    @Override
    public void surfaceCreated(SurfaceHolder holder) {
        super.surfaceCreated(holder);
        applySurface120Hz(holder.getSurface());
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) {
            applyImmersiveMode();
            try {
                View decor = getWindow().getDecorView();
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
                    updateSafeInsets(decor.getRootWindowInsets());
                }
            } catch (Throwable ignored) {}
        }
    }

    private void configureHighRefreshRate() {
        try {
            Display display = Build.VERSION.SDK_INT >= Build.VERSION_CODES.R
                ? getDisplay()
                : getWindowManager().getDefaultDisplay();
            if (display == null) return;
            Display.Mode best = display.getMode();
            for (Display.Mode m : display.getSupportedModes()) {
                if (m.getPhysicalWidth() == best.getPhysicalWidth()
                    && m.getPhysicalHeight() == best.getPhysicalHeight()
                    && m.getRefreshRate() > best.getRefreshRate()) {
                    best = m;
                }
            }
            maxDisplayHz = Math.max(60f, best.getRefreshRate());
            WindowManager.LayoutParams lp = getWindow().getAttributes();
            lp.preferredDisplayModeId = best.getModeId();
            lp.preferredRefreshRate = maxDisplayHz;
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                lp.layoutInDisplayCutoutMode =
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
            }
            getWindow().setAttributes(lp);
        } catch (Throwable ignored) {}
    }

    private void applySurface120Hz(Surface surface) {
        if (surface == null) return;
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                surface.setFrameRate(
                    maxDisplayHz,
                    Surface.FRAME_RATE_COMPATIBILITY_FIXED_SOURCE,
                    Surface.CHANGE_FRAME_RATE_ALWAYS
                );
            } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                surface.setFrameRate(maxDisplayHz, Surface.FRAME_RATE_COMPATIBILITY_FIXED_SOURCE);
            }
        } catch (Throwable ignored) {}
    }

    private void configureGameMode() {
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                GameManager gm = getSystemService(GameManager.class);
                if (gm != null) {
                    gm.setGameState(new GameState(false, GameState.MODE_GAMEPLAY_UNINTERRUPTIBLE));
                }
            }
        } catch (Throwable ignored) {}
    }

    private void applyImmersiveMode() {
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                getWindow().setDecorFitsSystemWindows(false);
                WindowInsetsController c = getWindow().getInsetsController();
                if (c != null) {
                    c.hide(WindowInsets.Type.statusBars() | WindowInsets.Type.navigationBars());
                    c.setSystemBarsBehavior(
                        WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                    );
                }
            } else {
                getWindow().getDecorView().setSystemUiVisibility(
                    View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                        | View.SYSTEM_UI_FLAG_FULLSCREEN
                        | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                        | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                        | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                        | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                );
            }
        } catch (Throwable ignored) {}
    }

    // Native Rust JNI entry point for crisp tactile medieval haptics on Android 8-15!
    // pattern: 0=Select, 1=Move, 2=Step, 3=Capture, 4=Castle, 5=Check, 6=Victory/Promo, 7=LowClock
    public void triggerHaptic(int pattern) {
        try {
            Vibrator vib = cachedVibrator;
            if (vib == null) {
                initVibrator();
                vib = cachedVibrator;
            }
            if (vib == null || !vib.hasVibrator()) return;

            // Modern LRA Haptic Composition Primitives (API 30+ / 31+ flagship motors)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R && supportsLraPrimitives) {
                VibrationEffect lra = null;
                switch (pattern) {
                    case 0: // Select / Pickup -> crisp LRA CLICK
                        lra = VibrationEffect.startComposition()
                            .addPrimitive(VibrationEffect.Composition.PRIMITIVE_CLICK, 0.55f)
                            .compose();
                        break;
                    case 1: // Piece Move / Stone Thud -> resonant LRA THUD
                        lra = VibrationEffect.startComposition()
                            .addPrimitive(VibrationEffect.Composition.PRIMITIVE_THUD, 0.85f)
                            .compose();
                        break;
                    case 2: // March Footstep -> subtle LOW_TICK (API 31+) or light CLICK
                        lra = VibrationEffect.startComposition()
                            .addPrimitive(
                                supportsLraLowTick
                                    ? VibrationEffect.Composition.PRIMITIVE_LOW_TICK
                                    : VibrationEffect.Composition.PRIMITIVE_CLICK,
                                0.32f
                            )
                            .compose();
                        break;
                    case 3: // Steel Capture Clash -> heavy THUD + crisp steel CLICK
                        lra = VibrationEffect.startComposition()
                            .addPrimitive(VibrationEffect.Composition.PRIMITIVE_THUD, 1.0f)
                            .addPrimitive(VibrationEffect.Composition.PRIMITIVE_CLICK, 0.90f, 24)
                            .compose();
                        break;
                    default:
                        break;
                }
                if (lra != null) {
                    vib.vibrate(lra);
                    return;
                }
            }

            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                VibrationEffect effect;
                switch (pattern) {
                    case 0: // Select / Pickup
                        effect = VibrationEffect.createOneShot(10, 72);
                        break;
                    case 1: // Piece Move / Stone Thud
                        effect = VibrationEffect.createOneShot(18, 125);
                        break;
                    case 2: // March Footstep
                        effect = VibrationEffect.createOneShot(7, 48);
                        break;
                    case 3: // Steel Capture Clash (double-strike!)
                        effect = VibrationEffect.createWaveform(
                            new long[]{0, 24, 24, 34},
                            new int[]{0, 235, 0, 180},
                            -1
                        );
                        break;
                    case 4: // Castle (twin stone rook slam)
                        effect = VibrationEffect.createWaveform(
                            new long[]{0, 18, 42, 22},
                            new int[]{0, 155, 0, 195},
                            -1
                        );
                        break;
                    case 5: // Check Warning Horn
                        effect = VibrationEffect.createWaveform(
                            new long[]{0, 32, 48, 44},
                            new int[]{0, 215, 0, 255},
                            -1
                        );
                        break;
                    case 6: // Victory / Promotion Fanfare
                        effect = VibrationEffect.createWaveform(
                            new long[]{0, 20, 36, 28, 44, 58},
                            new int[]{0, 150, 0, 205, 0, 255},
                            -1
                        );
                        break;
                    default: // 7 = Low Clock Tick / Subtle Tap
                        effect = VibrationEffect.createOneShot(9, 85);
                        break;
                }
                vib.vibrate(effect);
            } else {
                vib.vibrate(pattern == 3 || pattern == 5 ? 36 : 14);
            }
        } catch (Throwable ignored) {}
    }
}
