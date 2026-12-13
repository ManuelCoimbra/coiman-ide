package io.github.manuelcoimbra.coimanide;

import android.Manifest;
import android.app.Activity;
import android.content.ClipData;
import android.content.ContentResolver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.content.pm.ShortcutInfo;
import android.content.pm.ShortcutManager;
import android.database.Cursor;
import android.graphics.drawable.Icon;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.os.storage.StorageManager;
import android.os.storage.StorageVolume;
import android.provider.DocumentsContract;
import android.provider.OpenableColumns;
import android.provider.Settings;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * Files that aren't Coiman's own: given by another app (Open with, Share), chosen in the system's
 * file chooser, or on the device's storage.
 *
 * <p>Where the file itself can be reached it is opened there. Otherwise Coiman works on a copy in
 * {@code files/received}, and each save is written back to the app the file came from.
 */
final class Outside {
    static final int CHOOSE = 1;
    static final int ALLOW = 2;
    /** In the intents of the recent projects on the app's icon: the folder. */
    private static final String PROJECT = "project";

    private final Activity activity;
    /** A file may be large, or come from the network. One at a time, so that saves keep their order. */
    private final ExecutorService work = Executors.newSingleThreadExecutor();
    private final File received;
    /** Where each copy came from. */
    private final SharedPreferences origins;
    private boolean askedInVain;

    Outside(Activity activity) {
        this.activity = activity;
        // The name Coiman itself knows its folder by: /data/user/0/… is the same folder.
        File files = new File("/data/data/" + activity.getPackageName() + "/files");
        received = new File(files.isDirectory() ? files : activity.getFilesDir(), "received");
        origins = activity.getSharedPreferences("received", Context.MODE_PRIVATE);
    }

    /** A file to open in Coiman. */
    private static native void opened(String path);

    /** A folder to open as the project. */
    private static native void project(String path);

    private static native void failed(String why);

    private static native void notGivenBack(String why);

    /** Opens what another app gave. */
    @SuppressWarnings("deprecation")
    void take(Intent intent) {
        if (intent == null || (intent.getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0) {
            return;
        }
        String action = intent.getAction();
        String project = intent.getStringExtra(PROJECT);
        if (project != null) {
            project(project);
        } else if (Intent.ACTION_VIEW.equals(action) || Intent.ACTION_EDIT.equals(action)) {
            open(intent.getData(), intent.getFlags());
        } else if (Intent.ACTION_SEND.equals(action)) {
            Uri file = intent.getParcelableExtra(Intent.EXTRA_STREAM);
            CharSequence text = intent.getCharSequenceExtra(Intent.EXTRA_TEXT);
            if (file != null) {
                open(file, intent.getFlags());
            } else if (text != null) {
                text(text.toString(), intent.getStringExtra(Intent.EXTRA_SUBJECT));
            }
        } else if (Intent.ACTION_SEND_MULTIPLE.equals(action)) {
            ArrayList<Uri> files = intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM);
            for (Uri file : files == null ? new ArrayList<Uri>() : files) {
                open(file, intent.getFlags());
            }
        }
    }

    /** Puts the recent projects on the app's icon: a long press lists them, each may have an icon of its own. */
    void recent(String[] paths) {
        if (Build.VERSION.SDK_INT < 25) {
            return;
        }
        ShortcutManager icons = activity.getSystemService(ShortcutManager.class);
        if (icons == null) {
            return;
        }
        List<ShortcutInfo> all = new ArrayList<>();
        for (String path : paths) {
            String name = new File(path).getName();
            if (name.isEmpty()) {
                continue;
            }
            Intent open = new Intent(Intent.ACTION_VIEW)
                    .setClass(activity, CoimanActivity.class)
                    .putExtra(PROJECT, path);
            all.add(new ShortcutInfo.Builder(activity, path)
                    .setShortLabel(name)
                    .setLongLabel(name)
                    .setIcon(Icon.createWithResource(activity, activity.getApplicationInfo().icon))
                    .setRank(all.size())
                    .setIntent(open)
                    .build());
        }
        try {
            icons.setDynamicShortcuts(all);
        } catch (IllegalArgumentException | IllegalStateException e) {
            // More than this launcher takes, or the device is locked: the icon only opens Coiman.
        }
    }

    /** The system's file chooser: the device, its cards and the clouds whose apps are installed. */
    void choose() {
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT)
                .addCategory(Intent.CATEGORY_OPENABLE)
                .setType("*/*")
                .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
        try {
            activity.startActivityForResult(intent, CHOOSE);
        } catch (RuntimeException e) {
            failed(words(e));
        }
    }

    void chosen(Intent answer) {
        if (answer == null) {
            return;
        }
        ClipData several = answer.getClipData();
        if (several == null) {
            open(answer.getData(), answer.getFlags());
            return;
        }
        for (int i = 0; i < several.getItemCount(); i++) {
            open(several.getItemAt(i).getUri(), answer.getFlags());
        }
    }

    /** Asks for access to the device's storage; where Android asks no more, its settings page. */
    void allow() {
        if (askedInVain) {
            Uri app = Uri.fromParts("package", activity.getPackageName(), null);
            activity.startActivity(new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, app));
            return;
        }
        activity.requestPermissions(
                new String[] {Manifest.permission.READ_EXTERNAL_STORAGE, Manifest.permission.WRITE_EXTERNAL_STORAGE},
                ALLOW);
    }

    void answered() {
        askedInVain = !allowed()
                && !activity.shouldShowRequestPermissionRationale(Manifest.permission.WRITE_EXTERNAL_STORAGE);
    }

    private boolean allowed() {
        return activity.checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE)
                == PackageManager.PERMISSION_GRANTED;
    }

    /** The storage there is, a name and a folder after the other; null while Coiman has no access. */
    String[] storage() {
        if (!allowed()) {
            return null;
        }
        List<String> all = new ArrayList<>();
        StorageManager manager = (StorageManager) activity.getSystemService(Context.STORAGE_SERVICE);
        for (StorageVolume volume : manager.getStorageVolumes()) {
            File dir;
            if (Build.VERSION.SDK_INT >= 30) {
                dir = volume.getDirectory();
            } else if (volume.isPrimary()) {
                dir = Environment.getExternalStorageDirectory();
            } else {
                dir = new File("/storage/" + volume.getUuid());
            }
            if (dir != null && dir.canRead()) {
                all.add(volume.getDescription(activity));
                all.add(dir.getPath());
            }
        }
        return all.toArray(new String[0]);
    }

    /** Writes a saved copy back to where it came from. */
    void saved(String path) {
        String origin = origins.getString(path, null);
        if (origin == null) {
            return;
        }
        work.execute(() -> {
            try (InputStream from = new FileInputStream(path); OutputStream to = writer(Uri.parse(origin))) {
                copy(from, to);
            } catch (IOException | RuntimeException e) {
                notGivenBack(words(e));
            }
        });
    }

    /** For writing the whole file anew: without "t" the end of a longer one could stay. */
    private OutputStream writer(Uri file) throws IOException {
        ContentResolver resolver = activity.getContentResolver();
        OutputStream to;
        try {
            to = resolver.openOutputStream(file, "wt");
        } catch (IllegalArgumentException | UnsupportedOperationException | FileNotFoundException e) {
            to = resolver.openOutputStream(file, "rwt");
        }
        if (to == null) {
            throw new IOException("the app gave nothing to write to");
        }
        return to;
    }

    private void open(Uri file, int flags) {
        if (file == null) {
            return;
        }
        if ((flags & Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION) != 0) {
            int both = Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION;
            try {
                activity.getContentResolver().takePersistableUriPermission(file, flags & both);
            } catch (SecurityException e) {
                // It may be used until Coiman ends, then.
            }
        }
        work.execute(() -> {
            try {
                File there = onDisk(file);
                opened(there != null ? there.getPath() : received(file).getPath());
            } catch (IOException | RuntimeException e) {
                failed(words(e));
            }
        });
    }

    /** The file itself, where Coiman may read and write it. */
    private File onDisk(Uri file) {
        String path = null;
        if (ContentResolver.SCHEME_FILE.equals(file.getScheme())) {
            path = file.getPath();
        } else if (DocumentsContract.isDocumentUri(activity, file)) {
            String id = DocumentsContract.getDocumentId(file);
            int colon = id.indexOf(':');
            if ("com.android.externalstorage.documents".equals(file.getAuthority()) && colon > 0) {
                String volume = id.substring(0, colon);
                String root = volume.equals("primary")
                        ? Environment.getExternalStorageDirectory().getPath()
                        : "/storage/" + volume;
                path = root + "/" + id.substring(colon + 1);
            } else if (id.startsWith("raw:")) {
                path = id.substring(4);
            }
        }
        File there = path == null ? null : new File(path);
        return there != null && there.isFile() && there.canRead() && there.canWrite() ? there : null;
    }

    private File received(Uri file) throws IOException {
        File dir = new File(received, Integer.toHexString(file.toString().hashCode()));
        File copy = new File(dir, fileName(name(file)));
        File part = new File(dir, ".part");
        dir.mkdirs();
        try (InputStream from = activity.getContentResolver().openInputStream(file);
                OutputStream to = new FileOutputStream(part)) {
            if (from == null) {
                throw new IOException("the app gave nothing to read");
            }
            copy(from, to);
        } catch (IOException | RuntimeException e) {
            part.delete();
            throw e;
        }
        if (!part.renameTo(copy)) {
            throw new IOException("can't write " + copy);
        }
        origins.edit().putString(copy.getPath(), file.toString()).apply();
        return copy;
    }

    private void text(String text, String subject) {
        String day = new SimpleDateFormat("yyyy-MM-dd-HHmmss", Locale.ROOT).format(new Date());
        work.execute(() -> {
            File dir = new File(received, day);
            dir.mkdirs();
            File file = new File(dir, subject == null || subject.trim().isEmpty() ? "shared.txt" : fileName(subject) + ".txt");
            try (OutputStream to = new FileOutputStream(file)) {
                to.write(text.getBytes(StandardCharsets.UTF_8));
            } catch (IOException e) {
                failed(words(e));
                return;
            }
            opened(file.getPath());
        });
    }

    private String name(Uri file) {
        String[] columns = {OpenableColumns.DISPLAY_NAME};
        try (Cursor found = activity.getContentResolver().query(file, columns, null, null, null)) {
            if (found != null && found.moveToFirst() && found.getString(0) != null) {
                return found.getString(0);
            }
        } catch (RuntimeException e) {
            // The address has a name too.
        }
        String last = file.getLastPathSegment();
        return last == null ? "file" : last;
    }

    /** The name is the other app's word: never a path, nor a hidden file. */
    private static String fileName(String name) {
        String last = name.substring(name.lastIndexOf('/') + 1).replaceAll("[\\p{Cntrl}\\\\:*?\"<>|]", "_").trim();
        while (last.startsWith(".")) {
            last = last.substring(1);
        }
        if (last.length() > 80) {
            last = last.substring(last.length() - 80);
        }
        return last.isEmpty() ? "file" : last;
    }

    private static void copy(InputStream from, OutputStream to) throws IOException {
        byte[] some = new byte[64 * 1024];
        int n;
        while ((n = from.read(some)) > 0) {
            to.write(some, 0, n);
        }
        to.flush();
    }

    private static String words(Exception e) {
        return e.getMessage() == null ? e.getClass().getSimpleName() : e.getMessage();
    }
}
