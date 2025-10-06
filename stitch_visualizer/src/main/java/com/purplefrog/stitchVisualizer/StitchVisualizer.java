package com.purplefrog.stitchVisualizer;

import javafx.application.*;
import javafx.geometry.*;
import javafx.scene.*;
import javafx.scene.control.*;
import javafx.scene.layout.*;
import javafx.scene.transform.*;
import javafx.stage.*;

import java.io.*;
import java.net.*;
import java.nio.channels.*;
import java.nio.file.*;
import java.util.*;

/**
 * Hello world!
 */
public class StitchVisualizer
{
    public static void main(String[] args)
    {
        Inner.main(args);
    }

    public static class Inner
        extends Application
    {
        public static void main(String[] args)
        {
            Path socketFile = unix_socket_path();
            UnixDomainSocketAddress addr = UnixDomainSocketAddress.of(socketFile);

            try (SocketChannel clientChannel = SocketChannel.open(StandardProtocolFamily.UNIX)) {
                System.out.println("try to connect to "+socketFile);
                clientChannel.connect(addr);
                System.out.println("connected to unix domain socket");

                AppServer.sendFilesToServer(args, clientChannel);

            } catch (Exception e) {
                e.printStackTrace();
                // could not connect to the server.  Let's start one
                System.err.println("no running instance?  Start our own window");

                launch(args);
            }
        }

        public void start(Stage stage)
            throws Exception
        {
            List<String> argv = this.getParameters().getRaw();
            if (argv.size() <= 0) {
                argv = Collections.singletonList("/tmp/dai2.csv");
            }

            TabPane tabPane = new TabPane();

            try {
                AppServer.start(unix_socket_path(), tabPane);
            } catch (Exception e) {
                e.printStackTrace();
                System.err.println("failed to start application socket");
            }

            int width = 1200;
            int height = 900;

            stage.setTitle("thread visualizer");

            for (String fname : argv) {

                add_tab_for_file(fname, width, height, tabPane);
            }

            Scene scene = new Scene(tabPane, width, height);
            stage.setScene(scene);
            stage.setOnHidden((evt) -> {
                System.exit(0);
            });
            stage.show();
        }
    }

    public static void add_tab_for_file(String fname, int width, int height, TabPane tabPane)
        throws IOException
    {
        StackPane root = new StackPane();

        StitchCanvas canvas = new StitchCanvas(EmbroideryPattern.parseCSV(new FileReader(fname)));
        root.getChildren().add(canvas);

        StitchControls controls = new StitchControls(canvas);
        root.getChildren().add(controls);

        {
            BoundingBox bbox = canvas.dataBoundingBox();
            Point2D cxy = StitchCanvas.getCenter(bbox);
            double mag = Math.min(width/bbox.getWidth(), height/bbox.getHeight());
            mag = mag*0.875;
            Scale scale = new Scale(mag, -mag, cxy.getX(), cxy.getY());
            canvas.getTransforms().add(scale);
        }
        Tab tab = new Tab(fname, root);
        tab.setOnClosed(event -> {
            handleTabClose(tabPane);
        });
        synchronized (tabPane) {
            tabPane.getTabs().add(tab);
        }
    }

    private static Path unix_socket_path()
    {
        File dir = new File("/tmp/my");
        if (!dir.exists()) {
            dir.mkdirs();
        }
        return Path.of("/tmp/my/stitch_visualizer");
    }

    public static void handleTabClose(TabPane tabPane)
    {
        if (tabPane.getTabs().isEmpty()) {
            System.exit(0);
        }
    }

    public static class Other
        extends Application
    {
        public static void main(String[] args)
        {
            launch(args);
        }

        public void start(Stage stage)
            throws Exception
        {
            stage.setTitle("resize test");

            StackPane root = new StackPane();

            StitchControls controls = new StitchControls(null);
            root.getChildren().add(controls);

            int width = 1200;
            int height = 900;

            Scene scene = new Scene(root, width, height);
            stage.setScene(scene);
            stage.show();
        }
    }
}
