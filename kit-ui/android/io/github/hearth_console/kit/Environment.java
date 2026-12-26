package io.github.hearth_console.kit;

import android.content.Context;
import android.system.ErrnoException;
import android.system.Os;
import android.util.Base64;
import android.util.Log;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.KeyStore;
import java.util.Collections;

/** What the libraries of an application look for in its process. */
final class Environment {
    private static final String TAG = "Hearth";

    private static boolean isPrepared;

    private Environment() {}

    /** To call before any of them is loaded. */
    static synchronized void prepare(Context context) {
        if (isPrepared) {
            return;
        }
        isPrepared = true;
        try {
            final File authorities = new File(context.getNoBackupFilesDir(), "authorities.pem");
            writeAuthorities(authorities);
            // Where the libraries look for them.
            Os.setenv("SSL_CERT_FILE", authorities.getPath(), true);
        } catch (IOException | GeneralSecurityException | ErrnoException error) {
            Log.e(TAG, "no server can be trusted", error);
        }
        try {
            // Where the files of the application are, which Qt only says once it starts.
            Os.setenv("HOME", context.getFilesDir().getPath(), true);
            // Where the programs that the application starts are.
            Os.setenv("HEARTH_LIBRARIES", context.getApplicationInfo().nativeLibraryDir, true);
        } catch (ErrnoException error) {
            Log.e(TAG, "the application cannot find its own files", error);
        }
    }

    /** The certificate authorities of the system, and those that its owner added. */
    private static void writeAuthorities(File file) throws IOException, GeneralSecurityException {
        final KeyStore store = KeyStore.getInstance("AndroidCAStore");
        store.load(null);
        try (OutputStream out = new FileOutputStream(file)) {
            for (String name : Collections.list(store.aliases())) {
                final byte[] certificate = store.getCertificate(name).getEncoded();
                final String text = "-----BEGIN CERTIFICATE-----\n"
                        + Base64.encodeToString(certificate, Base64.DEFAULT)
                        + "-----END CERTIFICATE-----\n";
                out.write(text.getBytes(StandardCharsets.US_ASCII));
            }
        }
    }
}
