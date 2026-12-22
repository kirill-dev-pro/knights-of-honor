module a_buy_food;

int a_deploy::main(CArmy *pArmy, long h);

void main(CArmy *pArmy, long h)
{
  a_deploy::main(pArmy, h);
  pArmy->ExecuteAction(AC_AI_BUY_FOOD, h);
};