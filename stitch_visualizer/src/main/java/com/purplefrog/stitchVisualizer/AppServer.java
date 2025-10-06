package com.purplefrog.stitchVisualizer;

import javafx.application.*;
import javafx.scene.control.*;

import java.io.*;
import java.net.*;
import java.nio.*;
import java.nio.channels.*;
import java.nio.file.*;

public class AppServer
    implements Runnable
{
    private final ServerSocketChannel channel;
    private final TabPane tabPane;

    public AppServer(Path socketFile, TabPane tabPane)
        throws IOException
    {
        Files.deleteIfExists(socketFile);
        UnixDomainSocketAddress addr = UnixDomainSocketAddress.of(socketFile);
        ServerSocketChannel channel = ServerSocketChannel.open(StandardProtocolFamily.UNIX);
        channel.bind(addr);
        System.out.println("listening on "+socketFile);
        this.channel = channel;
        this.tabPane = tabPane;
    }

    @Override
    public void run()
    {
        try {
            while (true) {
                SocketChannel client = channel.accept();
                new Thread(() -> {
                    try {
                        serveOne(client);
                    } catch (Exception e) {
                        e.printStackTrace();
                    }
                }).start();
            }
        } catch (IOException e) {
            e.printStackTrace();
        }
        try {
            this.channel.close();
        } catch (IOException e) {
            e.printStackTrace();
        }
    }

    private void serveOne(SocketChannel client)
        throws IOException, ClassNotFoundException
    {
        byte[] allBytes = slurp(client);
        String[] args = messageFrom(allBytes);
        Platform.runLater(() -> {
            for (String fname : args) {
                try {
                    StitchVisualizer.add_tab_for_file(fname, (int) this.tabPane.getWidth(), (int) this.tabPane.getHeight(), this.tabPane);
                } catch (IOException e) {
                    e.printStackTrace();
                }
            }
        });
    }

    public static byte[] slurp(SocketChannel client)
        throws IOException
    {
        ByteArrayOutputStream accum = new ByteArrayOutputStream();

        ByteBuffer tmp = ByteBuffer.allocate(64);
        while (true) {
            tmp.clear();
            int count = client.read(tmp);
            if (count < 1)
                break;
            accum.write(tmp.array(), 0, count);
        }

        return accum.toByteArray();
    }

    public static AppServer start(Path socketFile, TabPane tabPane)
        throws IOException
    {
        AppServer server = new AppServer(socketFile, tabPane);
        new Thread(server).start();
        return server;
    }

    public static void sendFilesToServer(String[] args, SocketChannel clientChannel)
        throws IOException
    {
        byte[] msg = messageFor(args);

        ByteBuffer buf = ByteBuffer.wrap(msg);
        while (buf.hasRemaining()) {
            clientChannel.write(buf);
        }
    }

    private static byte[] messageFor(String[] args)
        throws IOException
    {
        ByteArrayOutputStream accum = new ByteArrayOutputStream();
        ObjectOutputStream oos = new ObjectOutputStream(accum);
        oos.writeObject(args);
        oos.close();

        return accum.toByteArray();
    }

    private static String[] messageFrom(byte[] byteArray)
        throws IOException, ClassNotFoundException
    {
        ObjectInputStream ois = new ObjectInputStream(new ByteArrayInputStream(byteArray));
        Object args1 = ois.readObject();
        return (String[]) args1;
    }

}
