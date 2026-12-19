'use client';
import { memo } from 'react';

/** Buys an available item. */
export const Buy = memo(function BuyButton({ id }) {
  return id ? <button onClick={() => alert(id)}>Buy</button> : null;
});

export default memo(function Cart({ count }) {
  return <span>{count} items</span>;
});
