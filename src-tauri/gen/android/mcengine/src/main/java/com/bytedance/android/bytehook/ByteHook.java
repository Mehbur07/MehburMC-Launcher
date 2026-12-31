/*
 * ByteHook (ByteDance, 1.0.9, MIT) kütüphanesinin Java yüzü — yalnız native bildirimler.
 * https://github.com/bytedance/bhook
 */
package com.bytedance.android.bytehook;

import androidx.annotation.Keep;

/**
 * libbytehook.so yüklenirken (JNI_OnLoad) bu sınıfı adıyla arar ve aşağıdaki
 * yöntemleri ona bağlar. Sınıf ya da bir yöntem eksikse JNI_ERR döner:
 * libexithook.so yüklenemez, oyun ekranı çöker. Kancaları libexithook kendisi
 * kurduğu için bu yöntemler Java'dan çağrılmaz.
 */
@Keep
public final class ByteHook {
    private ByteHook() {
    }

    private static native String nativeGetVersion();

    private static native int nativeInit(int mode, boolean debug);

    private static native int nativeAddIgnore(String callerPathName);

    private static native int nativeGetMode();

    private static native boolean nativeGetDebug();

    private static native void nativeSetDebug(boolean debug);

    private static native boolean nativeGetRecordable();

    private static native void nativeSetRecordable(boolean recordable);

    private static native String nativeGetRecords(int itemFlags);

    private static native String nativeGetArch();
}
