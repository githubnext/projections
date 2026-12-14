import { Context, Effect, Layer } from "effect";

// The shop's convention: a service's tag names the store it owns in a static `store`.
export class Orders extends Context.Tag("shop/Orders")<
  Orders,
  { list: () => string[] }
>() {
  static readonly store = "orders";
}

export class Stores extends Context.Tag("shop/Stores")<
  Stores,
  { open: () => string[] }
>() {
  static readonly store = "stores";
}

// A service without a store of its own.
export class Checkout extends Context.Tag("shop/Checkout")<
  Checkout,
  { pay: () => number }
>() {}

const OrdersLive = Layer.succeed(Orders, { list: () => [] });
const StoresLive = Layer.succeed(Stores, { open: () => [] });
const CheckoutLive = Layer.effect(
  Checkout,
  Effect.gen(function* () {
    const orders = yield* Orders;
    return { pay: () => orders.list().length };
  }),
);

export const main = Effect.gen(function* () {
  const checkout = yield* Checkout;
  return checkout.pay();
}).pipe(
  Effect.provide(
    Layer.mergeAll(CheckoutLive.pipe(Layer.provide(OrdersLive)), StoresLive),
  ),
);
