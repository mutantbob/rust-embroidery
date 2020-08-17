package com.purplefrog.stitchVisualizer;

import javafx.scene.paint.*;
import org.apache.commons.csv.*;
import org.apache.log4j.*;

import java.io.*;
import java.util.*;
import java.util.stream.*;

public class EmbroideryPattern
{
    private static final Logger logger = Logger.getLogger(EmbroideryPattern.class);

    public List<PerThread> perThread;

    public EmbroideryPattern(List<PerThread> perThread)
    {
        this.perThread = perThread;
    }

    public static EmbroideryPattern parseCSV(Reader r)
        throws IOException
    {
        List<PerColor> colors = new ArrayList<PerColor>();

        List<PerThread> perThread = new ArrayList<PerThread>();

        List<Double> coordAccum = new ArrayList<Double>();

        int colorIndex = 0;

        CSVParser parser = CSVFormat.EXCEL.parse(r);
        for (CSVRecord record : parser) {
            Iterator<String> iter = unquote(record.iterator());
            if (! iter.hasNext())
                continue;
            String code = iter.next();
            try {
                if ("$".equals(code)) {
                    PerColor e = parsePerColor(iter);
                    colors.add(e);
                } else if ("*".equals(code)) {
                    String cmd = iter.next();
                    String x_ = iter.next();
                    try { Double.parseDouble(x_); }
                    catch (NumberFormatException e) {
                        logger.debug("trace", e);
                    }
                    if (x_.startsWith("\""))
                        System.out.println("doom");
                    double x = Double.parseDouble(x_);
                    double y = Double.parseDouble(iter.next());
                    if ("STITCH".equalsIgnoreCase(cmd)) {
                        coordAccum.add(x);
                        coordAccum.add(y);
                    } else if ("TRIM".equalsIgnoreCase(cmd)) {
                        PerThread tmp = new PerThread(colors.get(colorIndex), coordAccum);
                        perThread.add(tmp);

                        coordAccum.clear();
                        coordAccum.add(x);
                        coordAccum.add(y);

                    } else if ("JUMP".equalsIgnoreCase(cmd)) {
                        // throw away last coordinate to prevent stitch
                        if (coordAccum.size()>2) {
                            coordAccum.subList(coordAccum.size()-2, coordAccum.size()).clear();
                        } else {
                            coordAccum.clear();
                        }

                        coordAccum.add(x);
                        coordAccum.add(y);

                    } else if ("COLOR".equalsIgnoreCase(cmd)
                        || "end".equalsIgnoreCase(cmd)) {
                        PerThread tmp = new PerThread(colors.get(colorIndex), coordAccum);
                        perThread.add(tmp);
                        colorIndex++;
                        coordAccum.clear();
                    }
                }

            } catch (Exception e) {
                logger.warn("malfunction parsing CSV thread color \"$\" record #"+record.getRecordNumber(), e);
                e.printStackTrace();
            }
        }

        if (! coordAccum.isEmpty()) {
            PerThread tmp = new PerThread(colors.get(colorIndex), coordAccum);
            perThread.add(tmp);
        }

        return new EmbroideryPattern(perThread);
    }

    public static Iterator<String> unquote(Iterator<String> iterator)
    {
        return new UnquoteIterator(iterator);
    }

    public static PerColor parsePerColor(Iterator<String> iter)
    {
        int threadNum = Integer.parseInt(iter.next());
        double red = Double.parseDouble(iter.next())/255.0;
        double green = Double.parseDouble(iter.next())/255.0;
        double blue = Double.parseDouble(iter.next())/255.0;
        String colorName = iter.next();
        // don't care about catalog number
        return new PerColor(threadNum, new Color(red, green, blue, 1), colorName);
    }

    public static class PerColor
    {
        public final int threadNumber;
        public final Color color;
        public final String colorName;

        public PerColor(int threadNumber, Color color, String colorName)
        {
            this.threadNumber = threadNumber;
            this.color = color;
            this.colorName = colorName;
        }
    }

    public static class PerThread
        extends PerColor
    {
        public final Double[] coordinates;

        public PerThread(int threadNumber, Color color, String colorName, Double... coordinates)
        {
            super(threadNumber, color, colorName);
            this.coordinates = coordinates;
        }

        public PerThread(PerColor color, List<Double> coordinates)
        {
            this(color.threadNumber, color.color, color.colorName, coordinates.toArray(new Double[0]));
        }

        public OptionalDouble getMinX()
        {
            return IntStream.range(0, coordinates.length/2)
                .mapToDouble(i->coordinates[2*i]).min();
        }

        public OptionalDouble getMaxX()
        {
            return IntStream.range(0, coordinates.length/2)
                .mapToDouble(i->coordinates[2*i]).max();
        }

        public OptionalDouble getMinY()
        {
            return IntStream.range(0, coordinates.length/2)
                .mapToDouble(i->coordinates[1+2*i]).min();
        }

        public OptionalDouble getMaxY()
        {
            return IntStream.range(0, coordinates.length/2)
                .mapToDouble(i->coordinates[1+2*i]).max();
        }

        public int stitchCount()
        {
            return coordinates.length / 2;
        }
    }
}
