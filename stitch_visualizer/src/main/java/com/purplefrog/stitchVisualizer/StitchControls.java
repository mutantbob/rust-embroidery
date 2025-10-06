package com.purplefrog.stitchVisualizer;

import javafx.scene.*;
import javafx.scene.control.*;
import javafx.scene.layout.*;

public class StitchControls
    extends BorderPane
{
    private StitchCanvas canvas;

    public StitchControls(StitchCanvas canvas)
    {
        this.canvas = canvas;
        VBox vbox = new VBox();
        {
            Button plus = new Button("+");
            Button minus = new Button("-");

            plus.setOnMouseClicked(evt -> {
                canvas.zoomIn();
            });

            minus.setOnMouseClicked(evt -> {
                canvas.zoomOut();
            });

            HBox hbox = new HBox(plus, minus, new Label("zoom"));
            vbox.getChildren().add(hbox);
        }
        {
            Button plus = new Button("+");
            Button minus = new Button("-");

            plus.setOnMouseClicked(evt -> {
                canvas.increaseStrokeThickness();
            });

            minus.setOnMouseClicked(evt -> {
                canvas.decreaseStrokeThickness();
            });

            HBox hbox = new HBox(plus, minus, new Label("thread"));
            vbox.getChildren().add(hbox);
        }

        StitchScrubber scrubber = new StitchScrubber(canvas);

        BorderPane bpane = this;
        bpane.setLeft(vbox);
        bpane.setBottom(scrubber);
        bpane.setRight(new Label("right"));

        //getChildren().add(bpane);

        this.setPickOnBounds(false);
    }
}
