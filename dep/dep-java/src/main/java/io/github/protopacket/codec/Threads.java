package io.github.protopacket.codec;

/**
 * The functions of virtual threads, which Android doesn't have.
 */
public final class Threads {

    /** Whether the platform has virtual threads. */
    private static final boolean HAS_VIRTUAL = hasVirtual();

    private Threads() {}

    /**
     * Checks if the platform has virtual threads.
     *
     * @return whether it has them
     */
    private static boolean hasVirtual() {
        try {
            Thread.class.getMethod("ofVirtual");
            return true;
        } catch (NoSuchMethodException error) {
            return false;
        }
    }

    /**
     * Checks if the current thread is a virtual thread.
     *
     * @return whether it is one
     */
    public static boolean isVirtual() {
        return HAS_VIRTUAL && Thread.currentThread().isVirtual();
    }

    /**
     * Creates a new virtual thread, or a daemon thread on a platform without them.
     *
     * @param task the task of the thread
     * @return the thread, which isn't started
     */
    static Thread create(Runnable task) {
        if (HAS_VIRTUAL) {
            return Thread.ofVirtual().unstarted(task);
        }
        Thread thread = new Thread(task, "proto-packet-call");
        thread.setDaemon(true);
        return thread;
    }
}
