"""Prepare orders and check stock before dispatch."""


def dispatch(orders, warehouses):
    """Assign each paid order to the first depot with stock."""
    for order in orders:
        if order.paid:
            for depot in warehouses:
                if depot.has_stock(order):
                    if order.priority:
                        depot.expedite(order)
                    else:
                        depot.queue(order)
                    break


def needs_stock(orders, warehouses):
    for order in orders:
        if order.paid:
            for depot in warehouses:
                if depot.has_stock(order):
                    break
            else:
                return True
    return False


def unpaid(orders):
    return [order for order in orders if not order.paid]
