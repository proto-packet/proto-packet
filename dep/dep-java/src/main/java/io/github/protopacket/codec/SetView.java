package io.github.protopacket.codec;

import java.util.AbstractSet;
import java.util.Iterator;

/**
 * A view of the checked bytes of a set, which finds an element by its order.
 *
 * @param <T> the type of an element
 * @param <V> the type of the view of an element
 */
final class SetView<T, V> extends AbstractSet<V> {

    /** The elements, in order. */
    private final ListView<T, V> elements;

    /**
     * Creates a view of the elements.
     *
     * @param elements the elements, in order
     */
    SetView(ListView<T, V> elements) {
        this.elements = elements;
    }

    @Override
    public int size() {
        return this.elements.size();
    }

    @Override
    public Iterator<V> iterator() {
        return this.elements.iterator();
    }

    /**
     * Checks if the set has an element, which is any form of the element.
     *
     * @param value the element
     * @return whether the set has it
     */
    @Override
    public boolean contains(Object value) {
        return MapView.find(this.elements, value) >= 0;
    }
}
