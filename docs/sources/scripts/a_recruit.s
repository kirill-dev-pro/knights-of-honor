module a_recruit;

int a_deploy::main(CArmy *pArmy, long h);

void main(CArmy *pArmy, long h)
{
  a_deploy::main(pArmy, h);
  if (pArmy->IsInCastle())
    pArmy->ExecuteAction(AC_AI_RECRUIT, h);
};