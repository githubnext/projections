import java.io.IOException;
import java.net.ProtocolFamily;
import java.net.ServerSocket;
import java.net.SocketAddress;
import java.net.SocketOption;
import java.nio.channels.DatagramChannel;
import java.nio.channels.Pipe;
import java.nio.channels.ServerSocketChannel;
import java.nio.channels.SocketChannel;
import java.nio.channels.spi.AbstractSelector;
import java.nio.channels.spi.SelectorProvider;
import java.util.Set;

/** The JDK's own channels, reporting every port that a server socket channel binds, as Tomcat's do. */
public final class Ports extends SelectorProvider {
    private final SelectorProvider jdk;

    public Ports() throws ReflectiveOperationException {
        jdk = (SelectorProvider) Class.forName("sun.nio.ch.DefaultSelectorProvider").getMethod("get").invoke(null);
    }

    @Override
    public ServerSocketChannel openServerSocketChannel() throws IOException {
        return new Reporting(this, jdk.openServerSocketChannel());
    }

    @Override
    public DatagramChannel openDatagramChannel() throws IOException {
        return jdk.openDatagramChannel();
    }

    @Override
    public DatagramChannel openDatagramChannel(ProtocolFamily family) throws IOException {
        return jdk.openDatagramChannel(family);
    }

    @Override
    public Pipe openPipe() throws IOException {
        return jdk.openPipe();
    }

    @Override
    public AbstractSelector openSelector() throws IOException {
        return jdk.openSelector();
    }

    @Override
    public SocketChannel openSocketChannel() throws IOException {
        return jdk.openSocketChannel();
    }

    private static final class Reporting extends ServerSocketChannel {
        private final ServerSocketChannel jdk;

        Reporting(SelectorProvider provider, ServerSocketChannel jdk) {
            super(provider);
            this.jdk = jdk;
        }

        @Override
        public ServerSocketChannel bind(SocketAddress local, int backlog) throws IOException {
            System.err.println("PORT " + local);
            jdk.bind(local, backlog);
            return this;
        }

        @Override
        public SocketChannel accept() throws IOException {
            return jdk.accept();
        }

        @Override
        public ServerSocket socket() {
            return jdk.socket();
        }

        @Override
        public SocketAddress getLocalAddress() throws IOException {
            return jdk.getLocalAddress();
        }

        @Override
        public <T> ServerSocketChannel setOption(SocketOption<T> name, T value) throws IOException {
            jdk.setOption(name, value);
            return this;
        }

        @Override
        public <T> T getOption(SocketOption<T> name) throws IOException {
            return jdk.getOption(name);
        }

        @Override
        public Set<SocketOption<?>> supportedOptions() {
            return jdk.supportedOptions();
        }

        @Override
        protected void implCloseSelectableChannel() throws IOException {
            jdk.close();
        }

        @Override
        protected void implConfigureBlocking(boolean block) throws IOException {
            jdk.configureBlocking(block);
        }
    }
}
