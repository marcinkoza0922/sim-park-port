package io.github.simparkport;

import android.content.ContentResolver;
import android.database.Cursor;
import android.net.Uri;
import android.provider.DocumentsContract;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.ArrayList;
import java.util.List;

/**
 * Copies an original SimPark folder selected via Android's Storage Access Framework
 * ({@code ACTION_OPEN_DOCUMENT_TREE}) into the app's POSIX storage directory so the
 * native Rust archive readers can open files directly without SAF overhead.
 */
final class GameDataImporter {
    private static final int MAX_DEPTH = 8;
    private static final int COPY_BUFFER_BYTES = 64 * 1024;
    private static final String[] PROJECTION = new String[] {
        DocumentsContract.Document.COLUMN_DOCUMENT_ID,
        DocumentsContract.Document.COLUMN_DISPLAY_NAME,
        DocumentsContract.Document.COLUMN_MIME_TYPE,
    };

    interface ProgressCallback {
        void onProgress(int done, int total, String currentFile);
    }

    private static final class DocNode {
        final String docId;
        final String name;
        final boolean isDir;

        DocNode(String docId, String name, boolean isDir) {
            this.docId = docId;
            this.name = name;
            this.isDir = isDir;
        }
    }

    private static final class FileEntry {
        final String docId;
        final String relPath;

        FileEntry(String docId, String relPath) {
            this.docId = docId;
            this.relPath = relPath;
        }
    }

    private GameDataImporter() {}

    static void importTree(
            ContentResolver resolver,
            Uri treeUri,
            File destDir,
            ProgressCallback callback) throws IOException {
        String rootDocId = DocumentsContract.getTreeDocumentId(treeUri);
        String importRootId = resolveSimParkRoot(resolver, treeUri, rootDocId);

        List<FileEntry> files = new ArrayList<>();
        collectFiles(resolver, treeUri, importRootId, "", 0, files);
        if (files.isEmpty()) {
            throw new IOException("Selected folder is empty.");
        }

        if (!destDir.exists() && !destDir.mkdirs()) {
            throw new IOException("Could not create destination directory: " + destDir);
        }

        byte[] buffer = new byte[COPY_BUFFER_BYTES];
        int total = files.size();
        for (int i = 0; i < total; i++) {
            FileEntry entry = files.get(i);
            callback.onProgress(i, total, entry.relPath);
            copyDocument(resolver, treeUri, entry, destDir, buffer);
        }
        callback.onProgress(total, total, "");
    }

    private static String resolveSimParkRoot(
            ContentResolver resolver,
            Uri treeUri,
            String rootDocId) throws IOException {
        List<DocNode> rootChildren = listChildren(resolver, treeUri, rootDocId);

        // Case 1: User picked SIMPARK/ directly (contains DATA/SIMPARK.SPD).
        DocNode dataDir = findChildDir(rootChildren, "DATA");
        if (dataDir != null && containsFile(resolver, treeUri, dataDir.docId, "SIMPARK.SPD")) {
            return rootDocId;
        }

        // Case 2: User picked a parent folder containing SIMPARK/DATA/SIMPARK.SPD.
        DocNode simParkDir = findChildDir(rootChildren, "SIMPARK");
        if (simParkDir != null) {
            List<DocNode> nested = listChildren(resolver, treeUri, simParkDir.docId);
            DocNode nestedData = findChildDir(nested, "DATA");
            if (nestedData != null
                    && containsFile(resolver, treeUri, nestedData.docId, "SIMPARK.SPD")) {
                return simParkDir.docId;
            }
        }

        // Case 3: User picked SIMPARK/DATA/ itself.
        if (findChildFile(rootChildren, "SIMPARK.SPD") != null) {
            throw new IOException(
                    "You selected the DATA folder. Please go up one level and select the main SIMPARK folder (containing DATA/ and BACKGND.DWD).");
        }

        throw new IOException(
                "DATA/SIMPARK.SPD was not found in that folder. Please select your SIMPARK folder.");
    }

    private static boolean containsFile(
            ContentResolver resolver,
            Uri treeUri,
            String dirDocId,
            String targetName) {
        return findChildFile(listChildren(resolver, treeUri, dirDocId), targetName) != null;
    }

    private static DocNode findChildDir(List<DocNode> nodes, String name) {
        for (DocNode node : nodes) {
            if (node.isDir && node.name.equalsIgnoreCase(name)) {
                return node;
            }
        }
        return null;
    }

    private static DocNode findChildFile(List<DocNode> nodes, String name) {
        for (DocNode node : nodes) {
            if (!node.isDir && node.name.equalsIgnoreCase(name)) {
                return node;
            }
        }
        return null;
    }

    private static void collectFiles(
            ContentResolver resolver,
            Uri treeUri,
            String dirDocId,
            String prefix,
            int depth,
            List<FileEntry> out) {
        if (depth > MAX_DEPTH) {
            return;
        }
        for (DocNode node : listChildren(resolver, treeUri, dirDocId)) {
            if (!isSafeSegment(node.name)) {
                continue;
            }
            String rel = prefix.isEmpty() ? node.name : (prefix + "/" + node.name);
            if (node.isDir) {
                collectFiles(resolver, treeUri, node.docId, rel, depth + 1, out);
            } else {
                out.add(new FileEntry(node.docId, rel));
            }
        }
    }

    private static boolean isSafeSegment(String name) {
        if (name == null || name.isEmpty() || name.startsWith(".")) {
            return false;
        }
        return !name.equals(".")
                && !name.equals("..")
                && !name.contains("/")
                && !name.contains("\\");
    }

    private static List<DocNode> listChildren(
            ContentResolver resolver,
            Uri treeUri,
            String parentDocId) {
        List<DocNode> result = new ArrayList<>();
        Uri childrenUri = DocumentsContract.buildChildDocumentsUriUsingTree(treeUri, parentDocId);
        try (Cursor cursor = resolver.query(childrenUri, PROJECTION, null, null, null)) {
            if (cursor == null) {
                return result;
            }
            while (cursor.moveToNext()) {
                String docId = cursor.getString(0);
                String name = cursor.getString(1);
                String mime = cursor.getString(2);
                if (docId == null || name == null) {
                    continue;
                }
                boolean isDir = DocumentsContract.Document.MIME_TYPE_DIR.equals(mime);
                result.add(new DocNode(docId, name, isDir));
            }
        } catch (RuntimeException ignored) {
            // Skip unreadable subdirectories gracefully.
        }
        return result;
    }

    private static void copyDocument(
            ContentResolver resolver,
            Uri treeUri,
            FileEntry entry,
            File destDir,
            byte[] buffer) throws IOException {
        File target = new File(destDir, entry.relPath);
        File parent = target.getParentFile();
        if (parent != null && !parent.exists() && !parent.mkdirs()) {
            throw new IOException("Could not create folder: " + parent);
        }

        Uri docUri = DocumentsContract.buildDocumentUriUsingTree(treeUri, entry.docId);
        File tmp = new File(parent != null ? parent : destDir, target.getName() + ".part");
        try (InputStream in = resolver.openInputStream(docUri)) {
            if (in == null) {
                throw new IOException("Could not open " + entry.relPath);
            }
            try (FileOutputStream out = new FileOutputStream(tmp)) {
                int read;
                while ((read = in.read(buffer)) >= 0) {
                    if (read > 0) {
                        out.write(buffer, 0, read);
                    }
                }
            }
        } catch (IOException | SecurityException e) {
            //noinspection ResultOfMethodCallIgnored
            tmp.delete();
            throw new IOException("Failed copying " + entry.relPath + ": " + e.getMessage(), e);
        }

        if (target.exists() && !target.delete()) {
            //noinspection ResultOfMethodCallIgnored
            tmp.delete();
            throw new IOException("Could not replace existing file: " + entry.relPath);
        }
        if (!tmp.renameTo(target)) {
            //noinspection ResultOfMethodCallIgnored
            tmp.delete();
            throw new IOException("Could not finalize copied file: " + entry.relPath);
        }
    }
}
