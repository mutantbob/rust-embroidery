package com.purplefrog.stitchVisualizer;

import javafx.application.*;
import javafx.geometry.*;
import javafx.scene.*;
import javafx.scene.layout.*;
import javafx.scene.transform.*;
import javafx.stage.*;

import java.io.*;
import java.util.*;

/**
 * Hello world!
 *
 */
public class StitchVisualizer
    extends Application
{
    public static void main( String[] args )
    {
        launch(args);
    }

    public void start(Stage stage)
        throws Exception
    {
        List<String> argv = this.getParameters().getRaw();
        if (argv.size() <= 0) {
            argv = Collections.singletonList("/tmp/dai2.csv");
        }

        for (String fname : argv) {

            stage.setTitle("thread visualizer");

            StackPane root = new StackPane();

            StitchCanvas canvas = new StitchCanvas(EmbroideryPattern.parseCSV(new FileReader(fname)));
            root.getChildren().add(canvas);

            StitchControls controls = new StitchControls(canvas);
            root.getChildren().add(controls);

            int width = 1200;
            int height = 900;

            {
                BoundingBox bbox = canvas.dataBoundingBox();
                Point2D cxy = StitchCanvas.getCenter(bbox);
                double mag = Math.min(width / bbox.getWidth(), height / bbox.getHeight());
                mag = mag * 0.875;
                Scale scale = new Scale(mag, -mag, cxy.getX(), cxy.getY());
                canvas.getTransforms().add(scale);
            }

            Scene scene = new Scene(root, width, height);
            stage.setScene(scene);
            stage.show();

            stage = new Stage();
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
