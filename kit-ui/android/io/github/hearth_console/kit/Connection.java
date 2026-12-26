package io.github.hearth_console.kit;

import android.content.Context;
import android.net.ConnectivityManager;
import android.net.Network;
import android.net.NetworkCapabilities;

/** Tells the application whether the network is billed by the byte. */
public final class Connection {
    private static boolean isFollowed;

    private Connection() {}

    /** To call once the libraries of the application are loaded. */
    public static synchronized void follow(Context context) {
        if (isFollowed) {
            return;
        }
        isFollowed = true;
        final ConnectivityManager networks = context.getApplicationContext().getSystemService(ConnectivityManager.class);
        networks.registerDefaultNetworkCallback(new ConnectivityManager.NetworkCallback() {
            @Override
            public void onCapabilitiesChanged(Network network, NetworkCapabilities capabilities) {
                changed(!capabilities.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED));
            }

            @Override
            public void onLost(Network network) {
                changed(true);
            }
        });
    }

    /** See {@code kit-ui/src/android.rs}. */
    private static native void changed(boolean isMetered);
}
